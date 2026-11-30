"""Check discovery controls and profile-specific ranking defaults on an Android guest emulator."""
import argparse

from chapter_turns import Device, PACKAGE


def open_discovery(device):
    device.shell("am", "start", "-S", "-W", "-n", PACKAGE + "/com.longbridge.nsh.AppActivity")
    device.wait("本地作品流")
    width, height = device.screenshot().size
    for _ in range(6):
        screen = device.screen()
        if "发现作品" in screen:
            device.tap(screen["发现作品"])
            device.wait("登录以浏览作品")
            return
        device.shell("input", "swipe", str(width // 2), str(int(height * .8)),
                     str(width // 2), str(int(height * .25)), "350")
    raise RuntimeError("Discovery entry unavailable on the home page")


def check(device):
    if not device.serial.startswith("emulator-") or device.shell("getprop", "ro.kernel.qemu") != "1":
        raise RuntimeError("Use an Android test emulator with the guest profile")
    open_discovery(device)
    device.choose("作品来源")
    device.choose("关注新作")
    device.choose("关注可见性")
    device.choose("私密关注")
    device.choose("作品来源")
    device.choose("我的收藏")
    device.choose("收藏可见性 · 公开")
    device.choose("私密收藏")
    device.choose("收藏标签 · 全部标签")
    device.choose("未分类")
    device.wait("收藏可见性 · 私密", "收藏标签 · 未分类", "登录以浏览作品")
    device.choose("作品来源")
    device.choose("排行榜")
    screen = device.wait("应用日期")
    mode = next(label for label in screen if label.startswith("榜单模式 · "))
    device.choose(mode)
    device.choose("月榜")
    # Keep the test rerunnable on the same profile.
    if "设为此类型默认榜单" in device.screen():
        device.choose("设为此类型默认榜单")
    device.choose("作品类型")
    device.choose("小说")
    device.choose("登录以浏览作品")
    device.wait("使用 Refresh Token 登录")
    device.shell("input", "keyevent", "4")
    device.wait("应用日期", "登录以浏览作品")
    open_discovery(device)
    device.choose("作品来源")
    device.choose("排行榜")
    device.choose("榜单模式 · 月榜")
    device.choose("日榜")
    # Reset the disposable illustration profile to its original daily default.
    device.choose("设为此类型默认榜单")
    print(device.serial, "private following, private uncategorized bookmarks and stored ranking default passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    check(Device(parser.parse_args().serial))
