"""Run the iOS MP4 bridge against AVFoundation on a Mac with Xcode, ffmpeg and Pillow."""
import ctypes
import json
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageDraw


def check():
    source = Path(__file__).resolve().parents[1] / "ios" / "PixevalMp4.m"
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        library = root / "PixevalMp4.dylib"
        subprocess.run(["xcrun", "clang", "-dynamiclib", "-fobjc-arc", str(source),
                        "-framework", "Foundation", "-framework", "AVFoundation", "-framework", "CoreVideo",
                        "-framework", "CoreMedia", "-framework", "CoreGraphics", "-framework", "ImageIO",
                        "-o", str(library)], check=True)
        codec = ctypes.CDLL(str(library))
        codec.pixeval_mp4_encode.argtypes = [ctypes.POINTER(ctypes.c_char_p), ctypes.POINTER(ctypes.c_uint32),
                                             ctypes.c_size_t, ctypes.c_char_p]
        assert codec.pixeval_mp4_available()
        colors = [(215, 13, 9), (4, 202, 16), (12, 21, 210)]
        paths = []
        for i, color in enumerate(colors):
            path = root / f"帧-{i}.png"
            frame = Image.new("RGB", (63, 65), color)
            ImageDraw.Draw(frame).rectangle((0, 38, 62, 64), fill="white")
            frame.save(path)
            paths.append(bytes(path))
        for index, delays in enumerate(([80, 140, 270], [370], [90, 90, 90])):
            target = root / f"动画-{index}.mp4"
            length = len(delays)
            frames = (ctypes.c_char_p * length)(*paths[:length])
            times = (ctypes.c_uint32 * length)(*delays)
            assert codec.pixeval_mp4_encode(frames, times, length, bytes(target)) == 1
            data = json.loads(subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v:0",
                "-show_entries", "stream=codec_name,width,height,duration:frame=best_effort_timestamp_time",
                "-of", "json", str(target)]))
            stream, = data["streams"]
            assert (stream["codec_name"], stream["width"], stream["height"]) == ("h264", 64, 66)
            assert round(float(stream["duration"]) * 1000) == sum(delays)
            assert [round(float(f["best_effort_timestamp_time"]) * 1000) for f in data["frames"]] == [
                sum(delays[:i]) for i in range(length)]
            raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(target), "-fps_mode", "passthrough",
                                          "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            size = 64 * 66 * 3
            assert len(raw) == length * size
            for i in range(length):
                decoded = Image.frombytes("RGB", (64, 66), raw[i*size:(i+1)*size])
                assert max(abs(a-b) for a,b in zip(decoded.getpixel((20, 15)), colors[i])) < 24
                assert min(decoded.getpixel((20, 52))) > 228
        paths[1] = bytes(root / "missing-frame.png")
        assert codec.pixeval_mp4_encode((ctypes.c_char_p * 3)(*paths), (ctypes.c_uint32 * 3)(80, 140, 270),
                                        3, bytes(root / "incomplete.mp4")) == 0


if __name__ == "__main__":
    check()
