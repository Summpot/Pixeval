package io.github.pixeval.mobile;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.os.SystemClock;
import java.io.IOException;
import java.nio.ByteBuffer;

/** Encodes metadata-ordered Ugoira frames and their individual durations. */
public final class PixevalMp4 {
    private static final String MIME = MediaFormat.MIMETYPE_VIDEO_AVC;
    private static final int FLEX = MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible;

    private static MediaCodecInfo find(int width, int height) {
        for (MediaCodecInfo info : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (!info.isEncoder()) continue;
            for (String type : info.getSupportedTypes()) {
                if (!type.equalsIgnoreCase(MIME)) continue;
                MediaCodecInfo.CodecCapabilities caps = info.getCapabilitiesForType(type);
                if (width > 0 && !caps.getVideoCapabilities().isSizeSupported(width, height)) continue;
                for (int color : caps.colorFormats) if (color == FLEX) return info;
            }
        }
        return null;
    }

    public static boolean available() {
        try { return find(0, 0) != null; }
        catch (RuntimeException failure) { return false; }
    }

    public static String encode(String[] paths, long[] delays, String destination) {
        if (paths.length == 0 || paths.length != delays.length) return "帧序列与时长不匹配";
        try {
            encodeFrames(paths, delays, destination);
            return "";
        } catch (IOException | RuntimeException failure) {
            return "无法编码 MP4：" + failure.getClass().getSimpleName()
                + (failure instanceof FormatError ? " · " + failure.getMessage() : "");
        }
    }

    private static final class FormatError extends IOException {
        FormatError(String message) { super(message); }
    }

    private static BitmapFactory.Options bounds(String path) throws IOException {
        BitmapFactory.Options size = new BitmapFactory.Options();
        size.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(path, size);
        if (size.outWidth <= 0 || size.outHeight <= 0 || (long) size.outWidth * size.outHeight > 16777216L)
            throw new FormatError("帧损坏或尺寸超出范围");
        return size;
    }

    private static void encodeFrames(String[] paths, long[] delays, String destination) throws IOException {
        BitmapFactory.Options first = bounds(paths[0]);
        int width = (first.outWidth + 1) & ~1, height = (first.outHeight + 1) & ~1;
        MediaCodecInfo info = find(width, height);
        if (info == null) throw new FormatError("设备不支持此分辨率的 AVC 编码");
        for (long delay : delays) if (delay <= 0) throw new FormatError("帧时长无效");
        MediaFormat format = MediaFormat.createVideoFormat(MIME, width, height);
        format.setInteger(MediaFormat.KEY_COLOR_FORMAT, FLEX);
        format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT601_NTSC);
        format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED);
        format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO);
        format.setInteger(MediaFormat.KEY_FRAME_RATE, 30);
        format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
        format.setInteger(MediaFormat.KEY_BIT_RATE, (int) Math.min(32000000L, Math.max(400000L, (long) width * height * 6)));
        MediaCodec codec = MediaCodec.createByCodecName(info.getName());
        try {
            codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            codec.start();
            try {
                MediaMuxer mux = new MediaMuxer(destination, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
                try {
                    write(codec, mux, paths, delays, width, height, first.outWidth, first.outHeight);
                    mux.stop();
                } finally { mux.release(); }
            } finally { codec.stop(); }
        } finally { codec.release(); }
        PixevalMp4Timing.finish(destination, delays);
    }

    private static void write(MediaCodec codec, MediaMuxer mux, String[] paths, long[] delays,
                              int width, int height, int sourceWidth, int sourceHeight) throws IOException {
        int frame = 0, samples = 0, track = -1;
        boolean inputEnded = false;
        long pts = 0, idleSince = SystemClock.elapsedRealtime();
        MediaCodec.BufferInfo buffer = new MediaCodec.BufferInfo();
        while (true) {
            boolean advanced = false;
            if (!inputEnded) {
                int index = codec.dequeueInputBuffer(10000);
                if (index >= 0) {
                    if (frame == paths.length) {
                        codec.queueInputBuffer(index, 0, 0, pts, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                        inputEnded = true;
                    } else {
                        BitmapFactory.Options size = bounds(paths[frame]);
                        if (size.outWidth != sourceWidth || size.outHeight != sourceHeight)
                            throw new FormatError("各帧尺寸不一致");
                        Bitmap bitmap = BitmapFactory.decodeFile(paths[frame]);
                        if (bitmap == null) throw new FormatError("无法读取帧");
                        try (Image image = codec.getInputImage(index)) {
                            if (image == null) throw new FormatError("编码器未提供 YUV 输入图像");
                            paint(bitmap, image, width, height);
                        } finally { bitmap.recycle(); }
                        codec.queueInputBuffer(index, 0, width * height * 3 / 2, pts, 0);
                        pts = Math.addExact(pts, Math.multiplyExact(delays[frame++], 1000L));
                    }
                    advanced = true;
                }
            }
            int index = codec.dequeueOutputBuffer(buffer, inputEnded ? 10000 : 0);
            if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                if (track >= 0) throw new FormatError("编码器重复改变格式");
                track = mux.addTrack(codec.getOutputFormat());
                mux.start();
                advanced = true;
            } else if (index >= 0) {
                boolean last = (buffer.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0;
                try {
                    if (buffer.size > 0 && (buffer.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0) {
                        if (track < 0) throw new FormatError("缺少视频轨");
                        buffer.flags &= ~MediaCodec.BUFFER_FLAG_END_OF_STREAM;
                        mux.writeSampleData(track, codec.getOutputBuffer(index), buffer);
                        samples++;
                    }
                } finally { codec.releaseOutputBuffer(index, false); }
                if (last) {
                    if (samples != paths.length || track < 0) throw new FormatError("编码后的帧数不完整");
                    // MediaMuxer uses an empty final sample to preserve the last frame's own duration.
                    buffer.set(0, 0, pts, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                    mux.writeSampleData(track, ByteBuffer.allocate(0), buffer);
                    return;
                }
                advanced = true;
            }
            if (advanced) idleSince = SystemClock.elapsedRealtime();
            else if (SystemClock.elapsedRealtime() - idleSince > 15000) throw new FormatError("编码器无响应");
        }
    }

    private static void paint(Bitmap bitmap, Image image, int width, int height) {
        Image.Plane[] planes = image.getPlanes();
        int[] rows = new int[width * 2];
        ByteBuffer yPlane = planes[0].getBuffer(), uPlane = planes[1].getBuffer(), vPlane = planes[2].getBuffer();
        int yStride = planes[0].getRowStride(), uStride = planes[1].getRowStride(), vStride = planes[2].getRowStride();
        int yStep = planes[0].getPixelStride(), uStep = planes[1].getPixelStride(), vStep = planes[2].getPixelStride();
        int yStart = yPlane.position(), uStart = uPlane.position(), vStart = vPlane.position();
        int sourceWidth = bitmap.getWidth(), sourceHeight = bitmap.getHeight();
        for (int y = 0; y < height; y += 2) {
            bitmap.getPixels(rows, 0, width, 0, y, sourceWidth, Math.min(2, sourceHeight - y));
            for (int x = 0; x < width; x += 2) {
                int sumR = 0, sumG = 0, sumB = 0;
                for (int dy = 0; dy < 2; dy++) for (int dx = 0; dx < 2; dx++) {
                    int color = x+dx < sourceWidth && y+dy < sourceHeight ? rows[dy*width+x+dx] : 0;
                    int a = color >>> 24;
                    int r = ((color >>> 16) & 255) * a / 255;
                    int g = ((color >>> 8) & 255) * a / 255;
                    int b = (color & 255) * a / 255;
                    int luma = 16 + ((66*r + 129*g + 25*b + 128) >> 8);
                    yPlane.put(yStart + (y+dy)*yStride + (x+dx)*yStep, (byte)luma);
                    sumR += r; sumG += g; sumB += b;
                }
                int u = 128 + ((-38*sumR - 74*sumG + 112*sumB + 512) >> 10);
                int v = 128 + ((112*sumR - 94*sumG - 18*sumB + 512) >> 10);
                uPlane.put(uStart + y/2*uStride + x/2*uStep, (byte)u);
                vPlane.put(vStart + y/2*vStride + x/2*vStep, (byte)v);
            }
        }
    }
}
