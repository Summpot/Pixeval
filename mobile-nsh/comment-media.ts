// PixivReplyEmoji and CommentImageHelper use these same IDs on desktop.
const groups = [
  ["normal","surprise","serious","heaven","happy","excited","sing","cry"],
  ["normal2","shame2","love2","interesting2","blush2","fire2","angry2","shine2","panic2"],
  ["normal3","satisfaction3","surprise3","smile3","shock3","gaze3","wink3","happy3","excited3","love3"],
  ["normal4","surprise4","serious4","love4","shine4","sweat4","shame4","sleep4"],
  ["heart","teardrop","star"],
];
export const emoji = groups.flatMap((group, index) => group.map((name, n) => ({
  token:"("+name+")", label:name, url:`https://s.pximg.net/common/images/emoji/${100 * (index+1) + n + 1}.png`,
})));
export const stamps = [3,4,2,1].flatMap(group => Array.from({length:10}, (_, i) => {
  const id = 100 * group + i + 1;
  return { id, url:`https://s.pximg.net/common/images/stamp/generated-stamps/${id}_s.jpg` };
}));
const urls = new Map(emoji.map(item => [item.token, item.url]));
export function parts(text: string) {
  return text.split(/(\([a-z]+[2-4]?\))/g).filter(Boolean).map(value => ({value, url:urls.get(value)}));
}
