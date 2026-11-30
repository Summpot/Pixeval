import {cleanup,effect,lifecycle,signal,Text,View} from "nsh";
import {Button,Input,MenuButton} from "nsh/base";

export function ReaderPlayback(props:{position:()=>number; count:number; move:(to:number)=>void; scope:string}) {
  const settings=signal(false), playing=signal(false), seconds=signal("5"), loop=signal(false), message=signal("");
  const first=signal("1"), last=signal(String(props.count));
  let timer:ReturnType<typeof setTimeout>|undefined, alive=true;
  function stop(){clearTimeout(timer);timer=undefined;playing.set(false);}
  cleanup(()=>{alive=false;stop();});
  effect(()=>{if(lifecycle()!=="active")stop();});
  function tick(){
    if(!alive || !playing() || lifecycle()!=="active"){stop();return;}
    const next=props.position()+1;
    if(next>=Number(last()) && !loop()){stop();message.set("已播至末尾");return;}
    props.move(next>=Number(last()) || next<Number(first())-1 ? Number(first())-1 : next);
    timer=setTimeout(tick,Number(seconds())*1000);
  }
  function start(){
    const delay=Number(seconds());
    if(!Number.isInteger(delay)||delay<1||delay>3600){message.set("请输入 1 至 3600 秒");return;}
    const from=Number(first()), to=Number(last());
    if(!Number.isInteger(from)||!Number.isInteger(to)||from<1||to>props.count||from>=to){message.set("请选择至少两项的有效范围");return;}
    if(props.position()<from-1 || props.position()>=to || (!loop() && props.position()===to-1)) props.move(from-1);
    message.set("");settings.set(false);playing.set(true);timer=setTimeout(tick,delay*1000);
  }
  return <View class="gap-1">
    <Button class="min-h-11" onPress={()=>{if(playing()){stop();message.set("播放已停止");}else settings.set(!settings());}}>
      <Text>{playing()?"停止自动播放":"自动播放"}</Text></Button>
    <If when={settings()}><View class="gap-1">
      <Text>{`播放范围 · ${props.scope}`}</Text>
      <View class="flex-row gap-2"><Input class="flex-1" accessibilityLabel="播放起点" keyboardType="number-pad" value={first()} onChange={({value})=>first.set(value)}/>
        <Input class="flex-1" accessibilityLabel="播放终点" keyboardType="number-pad" value={last()} onChange={({value})=>last.set(value)}/></View>
      <Input testID="playback-seconds" accessibilityLabel="播放间隔秒数" keyboardType="number-pad" value={seconds()} onChange={({value})=>seconds.set(value)}/>
      <MenuButton class="min-h-11" accessibilityLabel="播放顺序" items={[{id:"once",label:"顺序播放",checked:!loop()},{id:"loop",label:"循环播放",checked:loop()}]}
        onSelect={({id})=>loop.set(id==="loop")}><Text>{loop()?"循环播放":"顺序播放"}</Text></MenuButton>
      <Button class="min-h-11" onPress={start}><Text>开始自动播放</Text></Button>
    </View></If>
    <If when={message()}><Text>{message()}</Text></If>
  </View>;
}
