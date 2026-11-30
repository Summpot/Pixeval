import { t } from "nsh/i18n";
import { cleanup, computed, pixelRatio, Scroll, signal, Text, View, type JSX, type PressEvent, type ScrollRef } from "nsh";
import { OriginalPixels, PixelTile } from "pixeval/reader";

type Source = Awaited<ReturnType<typeof OriginalPixels.open>>;
type Point = {x:number; y:number};

// Positions are in unzoomed layout points. Only the visible original tiles
// are mounted, even for a very long or rotated page.
export function PixelReader(props:{
  width:number; height:number; rotation?:number; mirrored?:boolean;
  file:()=>Promise<string>; children:JSX.Element;
  tap?:(x:number, edge:boolean)=>void;
}) {
  const source = signal<Source|null>(null);
  const limits = signal({min:1,max:4});
  const viewport = signal({x:0,y:0,scale:1});
  const notice = signal("");
  let scroll!:ScrollRef;
  let active = true, opening = false;
  let requested: {from:number; to:number}|undefined;
  let target: Point|undefined;
  let previous: {point:Point; timer:ReturnType<typeof setTimeout>}|undefined;
  const turns = () => (props.rotation??0)%4;
  const inside = () => turns()%2 ? {w:props.height,h:props.width} : {w:props.width,h:props.height};
  function fit(s:Source) {const box=inside();return Math.min(box.w/s.width,box.h/s.height);}
  function exact(s:Source) {return 1/(fit(s)*pixelRatio());}
  const tiles = computed(()=>{
    const s=source();
    if(!s)return [];
    const {x,y,scale}=viewport(), factor=fit(s);
    if (!(factor>0 && scale>0) || scale < exact(s)*0.5) return [];
    const box=inside(), edge=s.tileSize;
    const radians=turns()*Math.PI/2, cos=Math.round(Math.cos(radians)), sin=Math.round(Math.sin(radians));
    const centerX=props.width/2, centerY=props.height/2;
    const left=(box.w-s.width*factor)/2, top=(box.h-s.height*factor)/2;
    const corners:Point[]=[];
    // A zoomed-out scroll view centers content that fits entirely.
    const dx=scale<1?(1-scale)*centerX:0, dy=scale<1?(1-scale)*centerY:0;
    for(const vx of [0,props.width]) for(const vy of [0,props.height]){
      const px=((x+vx-dx)/scale-centerX)*(props.mirrored?-1:1);
      const py=(y+vy-dy)/scale-centerY;
      corners.push({x:(px*cos+py*sin+box.w/2-left)/factor,y:(-px*sin+py*cos+box.h/2-top)/factor});
    }
    const range=(key:"x"|"y",size:number)=>{
      const coords=corners.map(point=>point[key]);
      return [Math.max(0,Math.floor(Math.min(...coords)/edge)),Math.min(Math.ceil(size/edge),Math.ceil(Math.max(...coords)/edge))];
    };
    const [c0,c1]=range("x",s.width),[r0,r1]=range("y",s.height);
    const result:{column:number;row:number;x:number;y:number;w:number;h:number}[]=[];
    for(let row=r0;row<r1;row++)for(let column=c0;column<c1;column++){
      result.push({column,row,x:left+column*edge*factor,y:top+row*edge*factor,
        w:Math.min(edge,s.width-column*edge)*factor,h:Math.min(edge,s.height-row*edge)*factor});
    }
    return result;
  });
  function release(){
    target=undefined;
    const s=source();
    source.set(null);
    if(s)void OriginalPixels.close(s.key);
  }
  cleanup(()=>{active=false;if(previous)clearTimeout(previous.timer);release();});
  function zoom(scale:number,point?:Point){
    const before=viewport();
    requested={from:before.scale,to:scale};
    viewport.set({...before,scale});
    scroll.zoomTo({scale,...point,animated:false});
  }
  async function load(point?:Point) {
    target=point;
    if(opening)return;
    opening=true;notice.set("");
    try {
      const file=await props.file();
      if(!active)return;
      const s=await OriginalPixels.open(file);
      if(!active){void OriginalPixels.close(s.key);return;}
      // Retain these limits until the page closes. Lowering the native
      // maximum while returning to fit can briefly clamp a 5x view to 4x.
      const scale=exact(s);
      limits.set({min:Math.min(1,scale),max:Math.max(4,scale)});
      source.set(s);
      // Commit the updated native min/max scale before sending zoomTo.
      if(target) {
        const at=target;
        setTimeout(()=>{if(active && source()?.key===s.key)zoom(exact(s),at);},0);
      }
    } catch(e){if(active)notice.set(String(e));}
    finally {opening=false;}
  }
  function toggle(point:Point){
    if(source() || viewport().scale>1.01){
      zoom(1);release();
    } else void load(point);
  }
  function press(e:PressEvent){
    if(e.clickCount===0){props.tap?.(e.position.x,false);return;}
    if(previous && Math.hypot(previous.point.x-e.position.x,previous.point.y-e.position.y)<32){
      clearTimeout(previous.timer);previous=undefined;toggle(e.position);return;
    }
    if(previous)clearTimeout(previous.timer);
    const point=e.position;
    previous={point,timer:setTimeout(()=>{previous=undefined;if(active)props.tap?.(point.x,!source()&&Math.abs(viewport().scale-1)<.01);},280)};
  }
  function overlay() {
    const {x,y,scale}=viewport(), box=inside();
    const w=box.w*scale,h=box.h*scale;
    return {position:"absolute" as const, width:w,height:h,
      left:(props.width*Math.max(1,scale)-w)/2-x,
      top:(props.height*Math.max(1,scale)-h)/2-y,
      transform:[{scaleX:props.mirrored?-1:1},{rotate:`${90*turns()}deg`}]};
  }
  return <View class="flex-1" style={{overflow:"hidden"}}>
    <Scroll ref={scroll} minimumZoomScale={limits().min}
      maximumZoomScale={limits().max} centerContent class="flex-1"
      onScroll={e=>{
        // Android may report the new offset alongside the previous scale on
        // the first callback of a programmatic zoom. Pans report both values.
        let scale=e.zoomScale;
        if(requested && Math.abs(scale-requested.from)<.001)scale=requested.to;
        else if(requested && Math.abs(scale-requested.to)>=.001)requested=undefined;
        viewport.set({x:e.offset.x,y:e.offset.y,scale});
        if(!source()&&!opening&&scale>1.35&&!notice())void load();}}>
      <View class="items-center justify-center" style={{width:props.width,height:props.height}} accessibilityLabel={t("gallery.Canvas")} onPress={press}>
        <View style={{pointerEvents:"none",width:inside().w,height:inside().h,flexShrink:0,
          transform:[{scaleX:props.mirrored?-1:1},{rotate:`${90*turns()}deg`}]}}>
          {props.children}
        </View>
      </View>
    </Scroll>
    <If when={source()}><View style={{...overlay(),pointerEvents:"none"}}>
      <Each of={tiles()} key={t=>`${t.column},${t.row}`}>{t=>
        <View style={{position:"absolute",left:t().x*viewport().scale,top:t().y*viewport().scale,
          width:t().w*viewport().scale,height:t().h*viewport().scale}}>
          <PixelTile sourceKey={source()?.key??""} column={t().column} row={t().row}/>
        </View>}</Each>
    </View></If>
    <If when={notice()}><Text>{notice()}</Text></If>
  </View>;
}
