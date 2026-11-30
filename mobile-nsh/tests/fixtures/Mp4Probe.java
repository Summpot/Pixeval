import io.github.pixeval.mobile.PixevalMp4;

/** Invoked on a test emulator. The encoder class is loaded from the installed app's APK. */
public final class Mp4Probe {
    public static void main(String[] args) {
        if (!PixevalMp4.available()) throw new AssertionError("No suitable AVC encoder");
        String folder = args[0];
        String[] paths = {folder+"/z.png", folder+"/a.png", folder+"/m.png"};
        String result = PixevalMp4.encode(paths, new long[]{80, 140, 270}, folder+"/sample.mp4");
        if (!result.isEmpty()) throw new AssertionError(result);
        result = PixevalMp4.encode(new String[]{paths[1]}, new long[]{370}, folder+"/single.mp4");
        if (!result.isEmpty()) throw new AssertionError(result);
        result = PixevalMp4.encode(paths, new long[]{90, 90, 90}, folder+"/equal.mp4");
        if (!result.isEmpty()) throw new AssertionError(result);
        if (PixevalMp4.encode(paths, new long[]{80}, folder+"/invalid.mp4").isEmpty()
                || PixevalMp4.encode(new String[]{paths[0], folder+"/missing.png"},
                    new long[]{80, 140}, folder+"/invalid.mp4").isEmpty())
            throw new AssertionError("Invalid input accepted");
    }
}
