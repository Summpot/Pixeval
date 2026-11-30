package io.github.pixeval.mobile;

import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** Preserves the last sample duration on muxers that ignore the empty EOS timestamp.
 * Only used on the private, single-video-track file just produced by MediaMuxer. */
final class PixevalMp4Timing {
    private static final int MAX_METADATA = 32 * 1024 * 1024;

    static void finish(String destination, long[] delays) throws IOException {
        try (RandomAccessFile file = new RandomAccessFile(destination, "rw")) {
            long end = file.length();
            for (long at = 0; at + 8 <= end;) {
                file.seek(at);
                long size = Integer.toUnsignedLong(file.readInt());
                int type = file.readInt();
                if (size == 1) size = file.readLong();
                if (size == 0) size = end - at;
                require(size >= 8 && size <= end - at);
                if (type == tag("moov")) {
                    require(size <= MAX_METADATA);
                    byte[] original = new byte[(int)size];
                    file.seek(at);
                    file.readFully(original);
                    byte[] updated = adjust(original, delays);
                    if (updated == null) return;
                    if (updated.length == original.length || at + size == end) {
                        file.seek(at);
                        file.write(updated);
                    } else {
                        // Keep every media chunk at its original offset if the timing table grows.
                        file.seek(end);
                        file.write(updated);
                        file.seek(at + 4);
                        file.writeInt(tag("free"));
                    }
                    return;
                }
                at += size;
            }
            throw new IOException("Missing movie metadata");
        }
    }

    private static byte[] adjust(byte[] bytes, long[] delays) throws IOException {
        ByteBuffer b = ByteBuffer.wrap(bytes);
        Box moov = new Box(b, 0, b.limit());
        Box movie = moov.child("mvhd"), track = moov.child("trak");
        Box trackHeader = track.child("tkhd"), media = track.child("mdia");
        Box mediaHeader = media.child("mdhd"), info = media.child("minf");
        Box table = info.child("stbl"), timing = table.child("stts");
        long scale = timescale(mediaHeader), movieScale = timescale(movie);
        int runs = timing.integer(4);
        require(runs > 0 && 16L + 8L * runs == timing.size);
        int frame = 0;
        long millis = 0, ticks = 0, lastDelta = 0;
        for (int run = 0; run < runs; run++) {
            int count = timing.integer(8 + run * 8);
            long delta = Integer.toUnsignedLong(timing.integer(12 + run * 8));
            require(count > 0 && count <= delays.length - frame);
            for (int i = 0; i < count; i++) {
                millis = Math.addExact(millis, delays[frame++]);
                long end = scaled(millis, scale);
                lastDelta = end - ticks;
                if (frame < delays.length) require(Math.abs(delta - lastDelta) <= 1);
                ticks = end;
            }
        }
        require(frame == delays.length && lastDelta > 0 && lastDelta <= 0xffffffffL);
        int lastCountAt = timing.start + timing.size - 8;
        if (Integer.toUnsignedLong(b.getInt(lastCountAt + 4)) == lastDelta) return null;
        long movieDuration = scaled(millis, movieScale);
        setDuration(mediaHeader, 16, 24, ticks);
        setDuration(movie, 16, 24, movieDuration);
        setDuration(trackHeader, 20, 28, movieDuration);
        Box edits = track.find("edts");
        if (edits != null) {
            Box list = edits.child("elst");
            require(list.integer(4) == 1);
            setDuration(list, 8, 8, movieDuration);
        }
        int lastCount = b.getInt(lastCountAt);
        if (lastCount == 1) {
            b.putInt(lastCountAt + 4, (int)lastDelta);
            return bytes;
        }
        b.putInt(lastCountAt, lastCount - 1);
        b.putInt(timing.start + 12, runs + 1);
        for (Box box : new Box[]{moov, track, media, info, table, timing})
            b.putInt(box.start, box.size + 8);
        byte[] expanded = Arrays.copyOf(bytes, bytes.length + 8);
        int insert = lastCountAt + 8;
        System.arraycopy(bytes, insert, expanded, insert + 8, bytes.length - insert);
        ByteBuffer.wrap(expanded).putInt(insert, 1).putInt(insert + 4, (int)lastDelta);
        return expanded;
    }

    private static long scaled(long millis, long scale) {
        return Math.addExact(Math.multiplyExact(millis, scale), 500) / 1000;
    }

    private static long timescale(Box header) throws IOException {
        long value = Integer.toUnsignedLong(header.integer(header.version() == 0 ? 12 : 20));
        require(value > 0);
        return value;
    }

    private static void setDuration(Box box, int v0, int v1, long value) throws IOException {
        if (box.version() == 0) {
            require(value <= 0xffffffffL);
            box.integer(v0);
            box.data.putInt(box.start + 8 + v0, (int)value);
        } else {
            box.integer(v1 + 4);
            box.data.putLong(box.start + 8 + v1, value);
        }
    }

    private static final class Box {
        final ByteBuffer data;
        final int start, size;
        Box(ByteBuffer data, int start, int limit) throws IOException {
            this.data = data;
            this.start = start;
            require(start >= 0 && limit - start >= 8);
            size = data.getInt(start);
            require(size >= 8 && size <= limit - start);
        }
        int integer(int offset) throws IOException {
            require(offset >= 0 && offset <= size - 12);
            return data.getInt(start + 8 + offset);
        }
        int version() throws IOException {
            int value = integer(0) >>> 24;
            require(value <= 1);
            return value;
        }
        Box find(String name) throws IOException {
            int key = tag(name);
            for (int p = start + 8; p < start + size;) {
                Box child = new Box(data, p, start + size);
                if (data.getInt(p + 4) == key) return child;
                p += child.size;
            }
            return null;
        }
        Box child(String name) throws IOException {
            Box result = find(name);
            require(result != null);
            return result;
        }
    }

    private static int tag(String name) {
        return ByteBuffer.wrap(name.getBytes(StandardCharsets.US_ASCII)).getInt();
    }
    private static void require(boolean condition) throws IOException {
        if (!condition) throw new IOException("Unexpected AVC timing metadata");
    }
}
