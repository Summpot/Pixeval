// A read page can change several times while a request is in flight. Serialize
// writes, and discard a queued page if a newer local page has replaced it.
export function markerWriter(write:(page:number)=>Promise<void>, report:(failure:string)=>void, delay=1500) {
  let revision=0, closed=false, queue=Promise.resolve();
  let timer:ReturnType<typeof setTimeout>|undefined;
  function change(page:number) {
    if(closed)return;
    const mine=++revision;
    if(timer!==undefined)clearTimeout(timer);
    timer=setTimeout(()=>{
      timer=undefined;
      queue=queue.then(async()=>{
        if(closed || revision!==mine)return;
        try {
          await write(page);
          if(!closed && revision===mine)report("");
        } catch(e) {
          if(!closed && revision===mine)report(String(e));
        }
      });
    },delay);
  }
  function close(){closed=true;if(timer!==undefined)clearTimeout(timer);}
  return {change,close};
}
