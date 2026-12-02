import { Image, nativeComponent, token } from "nsh";
import alert from "../assets/icons/alert.svg";
import arrowDown from "../assets/icons/arrow-down.svg";
import arrowUp from "../assets/icons/arrow-up.svg";
import back from "../assets/icons/back.svg";
import book from "../assets/icons/book.svg";
import bookmark from "../assets/icons/bookmark.svg";
import check from "../assets/icons/check.svg";
import checkCircle from "../assets/icons/check-circle.svg";
import chevronDown from "../assets/icons/chevron-down.svg";
import chevronRight from "../assets/icons/chevron-right.svg";
import clock from "../assets/icons/clock.svg";
import close from "../assets/icons/close.svg";
import compass from "../assets/icons/compass.svg";
import copy from "../assets/icons/copy.svg";
import download from "../assets/icons/download.svg";
import edit from "../assets/icons/edit.svg";
import expand from "../assets/icons/expand.svg";
import eye from "../assets/icons/eye.svg";
import filter from "../assets/icons/filter.svg";
import folder from "../assets/icons/folder.svg";
import grid from "../assets/icons/grid.svg";
import grip from "../assets/icons/grip.svg";
import heart from "../assets/icons/heart.svg";
import history from "../assets/icons/history.svg";
import home from "../assets/icons/home.svg";
import image from "../assets/icons/image.svg";
import info from "../assets/icons/info.svg";
import layers from "../assets/icons/layers.svg";
import library from "../assets/icons/library.svg";
import link from "../assets/icons/link.svg";
import menu from "../assets/icons/menu.svg";
import message from "../assets/icons/message.svg";
import minus from "../assets/icons/minus.svg";
import more from "../assets/icons/more.svg";
import pause from "../assets/icons/pause.svg";
import play from "../assets/icons/play.svg";
import plus from "../assets/icons/plus.svg";
import refresh from "../assets/icons/refresh.svg";
import rotate from "../assets/icons/rotate.svg";
import search from "../assets/icons/search.svg";
import settings from "../assets/icons/settings.svg";
import share from "../assets/icons/share.svg";
import trash from "../assets/icons/trash.svg";
import user from "../assets/icons/user.svg";
import users from "../assets/icons/users.svg";

export const icons = {
  "alert": alert,
  "arrow-down": arrowDown,
  "arrow-up": arrowUp,
  "back": back,
  "book": book,
  "bookmark": bookmark,
  "check": check,
  "check-circle": checkCircle,
  "chevron-down": chevronDown,
  "chevron-right": chevronRight,
  "clock": clock,
  "close": close,
  "compass": compass,
  "copy": copy,
  "download": download,
  "edit": edit,
  "expand": expand,
  "eye": eye,
  "filter": filter,
  "folder": folder,
  "grid": grid,
  "grip": grip,
  "heart": heart,
  "history": history,
  "home": home,
  "image": image,
  "info": info,
  "layers": layers,
  "library": library,
  "link": link,
  "menu": menu,
  "message": message,
  "minus": minus,
  "more": more,
  "pause": pause,
  "play": play,
  "plus": plus,
  "refresh": refresh,
  "rotate": rotate,
  "search": search,
  "settings": settings,
  "share": share,
  "trash": trash,
  "user": user,
  "users": users,
} as const;

export type IconName = keyof typeof icons;

const AndroidVectorIcon = nativeComponent<{ src: string; tintColor: string }>("pixeval.vector-icon", {
  props: ["src", "tintColor"],
});
let useAndroidVectors = false;
export function enableAndroidVectorIcons() {
  useAndroidVectors = true;
}

export function Icon(props: { name: IconName; size?: number; color?: string; testID?: string }) {
  if (useAndroidVectors) {
    return <AndroidVectorIcon src={icons[props.name].url} tintColor={props.color ?? token("foreground")}
      testID={props.testID} accessibilityElementsHidden
      style={{ width: props.size ?? 24, height: props.size ?? 24, flexShrink: 0, pointerEvents: "none" }} />;
  }
  return <Image src={icons[props.name]} testID={props.testID} accessibilityElementsHidden
    style={{ width: props.size ?? 24, height: props.size ?? 24, flexShrink: 0,
      tintColor: props.color ?? token("foreground"), pointerEvents: "none" }} />;
}
