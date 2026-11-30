import {cleanup,locale,Scroll,signal,Text,View} from "nsh";
import {Button,MenuButton,NavPage,TextView} from "nsh/base";
import {MobileHelp} from "pixeval/reader";

const topics=["simple-filters","filters","macros","subscriptions"] as const;
const names:Record<string,string>={"zh-Hans":"简体中文","en-US":"English","ru-RU":"Русский","fr-FR":"Français"};
const copy={
  "zh-Hans":{title:"使用帮助",system:"跟随系统",topics:["筛选示例","筛选语法","下载路径宏","订阅下载"],fallback:"本主题使用",retry:"重试",
    subscriptions:"## 订阅来源\n\n打开「订阅下载」，选择「添加订阅」。用户 ID 可订阅投稿或收藏，系列 ID 可订阅漫画或小说系列。\n\n## 同步与保留文件\n\n登录后可同步单项或全部订阅。「同步设置」可启用前台自动同步。更换或取消来源后，已排队的任务和已有成品留在原文件夹。"},
  "en-US":{title:"Help",system:"Use device language",topics:["Filter examples","Filter syntax","Download path macros","Subscriptions"],fallback:"This topic is shown in",retry:"Retry",
    subscriptions:"## Add a source\n\nOpen subscription downloads and add a source. Use a user ID for posts or bookmarks, or a series ID for a manga or novel series.\n\n## Sync and keep files\n\nSign in to sync one source or all subscriptions. In sync settings you can enable automatic checks while the app is in the foreground. Changing or removing a source keeps its queued tasks and downloaded files in the original folder."},
  "ru-RU":{title:"Справка",system:"Язык устройства",topics:["Примеры фильтров","Синтаксис фильтров","Макросы пути загрузки","Подписки"],fallback:"Язык этой темы",retry:"Повторить",
    subscriptions:"## Добавление источника\n\nОткройте загрузки по подпискам и добавьте источник. Укажите ID пользователя для публикаций или закладок либо ID серии для манги или романов.\n\n## Синхронизация и файлы\n\nПосле входа можно синхронизировать одну или все подписки. В настройках можно включить автоматические проверки, пока приложение на экране. При смене или удалении источника задания в очереди и скачанные файлы остаются в исходной папке."},
  "fr-FR":{title:"Aide",system:"Langue de l’appareil",topics:["Exemples de filtres","Syntaxe des filtres","Macros de chemin","Abonnements"],fallback:"Langue de cette rubrique",retry:"Réessayer",
    subscriptions:"## Ajouter une source\n\nOuvrez les téléchargements par abonnement et ajoutez une source. Utilisez l’identifiant d’un utilisateur pour ses publications ou ses favoris, ou celui d’une série de mangas ou de romans.\n\n## Synchroniser et conserver les fichiers\n\nConnectez-vous pour synchroniser un abonnement ou tous les abonnements. Les réglages permettent une vérification automatique lorsque l’application est au premier plan. Changer ou supprimer une source conserve les tâches en attente et les fichiers téléchargés dans leur dossier d’origine."},
};
export function Help(){
  const state=signal<Awaited<ReturnType<typeof MobileHelp.read>>|null>(null), topic=signal(0),error=signal("");
  const labels=()=>copy[(state()?.language??"zh-Hans") as keyof typeof copy]??copy["zh-Hans"];
  let active=true,version=0;cleanup(()=>{active=false;++version;});
  async function read(index=topic(),lang?:string){
    const request=++version;error.set("");
    try{
      if(lang!==undefined && state())await MobileHelp.setLanguage(state()!.profile,lang);
      const value=await MobileHelp.read(locale(),topics[index]);
      if(active && request===version){topic.set(index);state.set(value);}
    }catch(e){if(active && request===version)error.set(String(e));}
  }
  void read();
  return <NavPage title={labels().title}><View class="flex-1 p-3 gap-2">
    <If when={error()}><Text>{error()}</Text><Button onPress={()=>read()}><Text>{labels().retry}</Text></Button></If>
    <If when={state()}>
      <MenuButton class="min-h-11" accessibilityLabel={labels().system}
        items={[{id:"auto",label:labels().system,checked:!state()!.choice},...Object.entries(names).map(([id,label])=>({id,label,checked:state()!.choice===id}))]}
        onSelect={({id})=>read(topic(),id==="auto"?"":id)}><Text>{state()!.choice?names[state()!.language]:labels().system}</Text></MenuButton>
      <MenuButton class="min-h-11" accessibilityLabel={labels().topics[topic()]} items={labels().topics.map((label,i)=>({id:String(i),label,checked:i===topic()}))}
        onSelect={({id})=>read(Number(id))}><Text>{labels().topics[topic()]}</Text></MenuButton>
      <If when={state()!.language!==state()!.contentLanguage}><Text>{`${labels().fallback} · ${names[state()!.contentLanguage]}`}</Text></If>
      <Scroll class="flex-1"><TextView selectable markdown={topics[topic()]==="subscriptions"?labels().subscriptions:state()!.markdown}/></Scroll>
    </If>
  </View></NavPage>;
}
