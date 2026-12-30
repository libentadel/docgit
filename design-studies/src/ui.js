'use strict';
const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
const app=$('#app'), modal=$('#modal'), root=document.documentElement;
const I=(name,n=18)=>`<svg width="${n}" height="${n}" class="ico" aria-hidden="true"><use href="#i-${name}"/></svg>`;
const logo=`<svg width="32" height="32" class="logo" aria-hidden="true"><use href="#mark"/></svg><b class="word">DocGit</b>`;
const btn=(action,body,cls='',hint='',attr='')=>`<button data-do="${action}" class="${cls}" ${hint?'title="'+hint+'" aria-label="'+hint+'"':''} ${attr}>${body}</button>`;
const tool=(action,icon,hint,cls='')=>btn(action,I(icon), 'tool '+cls,hint);
const av=(k)=>`<span class="avatar ${k}">${({a:'MT',b:'DA',base:'YK',draft:'YK'})[k]}</span>`;
const names={base:'Original',a:'Mekdes T.',b:'Daniel A.',both:'Combined',draft:'Your draft'};
const versions=['base','a','b','draft'];
const labels={base:'Original',a:'Mekdes T.',b:'Daniel A.',draft:'Your draft'};
const data=[
 {title:'Survey schedule',where:'Study design',icon:'calendar-days',note:'The two edits affect different words. You can keep both.',base:'Visit [four] sites in [March].',a:'Visit [six] sites in March.',b:'Visit four sites in [May].',both:'Visit [six] sites in [May].',intro:'The team will monitor wolf activity across the Sanetti Plateau. ',end:' Each site will be visited at dawn and again before sunset.'},
 {title:'Walking routes',where:'Study design',icon:'route',note:'Mekdes extended the distance covered on each walk.',base:'Each route covers [two kilometres].',a:'Each route covers [three kilometres].',intro:'Observers will follow marked paths in pairs. ',end:' They will record the time and location of every sighting.'},
 {title:'Monitoring period',where:'Observations',icon:'calendar-range',note:'The reviewers suggest different durations. Choose one for the report.',base:'Monitor each pack for [14 days].',a:'Monitor each pack for [21 days].',b:'Monitor each pack for [28 days].',intro:'Begin at the first confirmed den sighting. ',end:' Repeat the count at the end of the season.'},
 {title:'Habitat notes',where:'Observations',icon:'pen-line',note:'Daniel adds a detail about seasonal variation.',base:'Record [vegetation cover].',b:'Record [vegetation cover and rainfall].',intro:'Use the same checklist at each station. ',end:' Photographs should include a scale reference.'},
 {title:'Transport budget',where:'Field logistics',icon:'table-2',note:'These proposals change the same amount. Select the figure to keep.',base:'Travel allowance: [6,000 ETB]',a:'Travel allowance: [7,500 ETB]',b:'Travel allowance: [8,000 ETB]',intro:'',end:'. The allowance includes fuel and local transfers.'},
 {title:'Data handover',where:'Field logistics',icon:'file-text',note:'Mekdes proposes a specific day for the handover.',base:'Submit field notes [each week].',a:'Submit field notes [each Friday].',intro:'Check the coordinates against the route map. ',end:' Keep a second copy with the field coordinator.'}
];
const p=new URLSearchParams(location.search), views=['review','compare','history'];
let view=views.includes(p.get('view'))?p.get('view'):'review', current=0, zoom=100, filter='all',left='base',right='a',past='a';
let theme=['light','dark'].includes(p.get('theme'))?p.get('theme'):'auto';
let tone=['ink','forest','clay'].includes(p.get('tone'))?p.get('tone'):'ink';
let answers=data.map(()=>null), undoStack=[],pick=null,focusMode=false,chapter=0,compact=false,tour=0,reduce=false;
const system=matchMedia('(prefers-color-scheme:dark)');
function colors(){
 root.dataset.theme=theme==='auto'?(system.matches?'dark':'light'):theme;
 root.dataset.tone=tone;root.dataset.layout=layout; root.classList.toggle('compact',compact);root.classList.toggle('still',reduce);
}
system.onchange=()=>{colors();render(true)};
const done=()=>answers.filter(Boolean).length, unresolved=i=>!answers[i], conflict=d=>d.a&&d.b&&!d.both;
const visible=()=>data.map((_,i)=>i).filter(i=>filter==='all'||(filter==='open'?unresolved(i):conflict(data[i])));
let timer;
function say(text){let m=$('#message');m.textContent=text;m.classList.add('show');clearTimeout(timer);timer=setTimeout(()=>m.classList.remove('show'),3000)}
const templates=['Studio','Margin','Ledger'];
let layout=templates.includes(p.get('layout'))?p.get('layout'):'Studio';
if(!p.has('tone'))tone=['ink','forest','clay'][templates.indexOf(layout)];
function chooser(){
 return '<div class="templateList">'+templates.map((t,i)=>btn('layout:'+t,
 `<span class="swatchView thumb${i}"><i></i><i></i><i></i></span><span><b>${t}</b><small>${['Keep the list, page and decision together.','Read a full page with notes in the margin.','Work through changes in a compact table.'][i]}</small></span>${I(layout===t?'check':'chevron-right',18)}`,layout===t?'on':'')).join('')+'</div>';
}
function margin(){
 const d=data[current];
 return `<div class="workspace margin ${focusMode?'focus':''}"><section class="desk">
 <div class="bar"><div class="row">${tool('undo','undo-2','Undo last decision')} ${done()} of 6 reviewed</div>${zoomTools()}${tool('focus',focusMode?'minimize-2':'maximize-2',focusMode?'Leave focus mode':'Focus on document')}</div>
 <div class="scroll pageScroll">${paper()}</div></section>
 <aside class="inspect"><div class="decHeader"><div class="row"><span class="label">In the margin</span>${steps()}</div><h2>${d.title}</h2><p>${d.note}</p></div><div class="optionlist">${options()}</div><div class="decBottom">${btn('apply',(answers[current]?'Update choice':pick==='both'?'Keep both edits':pick==='base'?'Keep original':'Keep selection')+I('arrow-right',17),'solid wide','',''+(!pick?'disabled':''))}${btn('next','Skip for now','wide skip')}</div></aside>
 </div>`
}
function ledger(){
 const d=data[current];
 return `<div class="workspace ledger">
 <div class="ledtop"><div class="row"><h2>Review log</h2><span class="label">${done()} / 6 done</span><div class="spacer"></div>
 <div class="switcher">${['All','Open','Conflicts'].map(f=>btn('filter:'+f.toLowerCase(),f+(f==='Conflicts'?' 2':''),filter===f.toLowerCase()?'on':'')).join('')}</div>
 ${tool('undo','undo-2','Undo last decision')}</div></div>
 <div class="ledgerBody"><div class="ledgerList"><div class="ledgerGrid legend"><span>No.</span><span>Passage</span><span>Original</span><span>Proposals</span><span>Review</span></div>
 ${visible().map(i=>{const r=data[i];return btn('jump:'+i,`
 <span class="mono">0${i+1}</span><span class="topic"><b>${r.title}</b><small>${r.where}</small></span><span>${plain(r.base)}</span><span class="proposal">${['a','b'].filter(k=>r[k]).map(k=>`<span>${av(k)} ${mark(r[k],k)}</span>`).join('')}</span>
 <span class="rowState ${answers[i]?'ok':conflict(r)?'amber':''}">${I(answers[i]?'circle-check':conflict(r)?'circle-alert':'circle-dot',15)} ${answers[i]?'Reviewed':conflict(r)?'Conflict':'Open'}</span>`,'ledgerGrid line '+(i===current?'sel':''))}).join('')||'<p class="empty">No remaining changes.</p>'}
 </div><aside class="ledgerDec"><div class="row"><span class="label">0${current+1} · ${d.title}</span>${steps()}</div>
 <h2>In context</h2>
 <div class="extract">${d.intro}<b>${pick==='base'?plain(d.base):mark(d[pick||'base'],pick||'conf')}</b>${d.end}</div>
 <div class="ledchoose"><h4>Keep in draft</h4>${['base','a','b','both'].filter(k=>d[k]).map(k=>btn('pick:'+k,names[k]+(pick===k?I('check',16):''),pick===k?'picked':'')).join('')}</div>
 <div class="decBottom">${btn('apply','Apply and continue'+I('arrow-right',17),'solid wide','',pick?'':'disabled')}${btn('tocanvas',I('book-open',16)+' Read on page','wide skip')}</div>
 </aside></div>
 </div>`
}

function header(){
 return `<header><div class="identity">${btn('welcome',logo,'brand','DocGit startup guide')}<i class="vline"></i>${btn('info',I('file-text',17)+'<span>Bale Mountains.docx</span>'+I('chevron-down',14),'filename','About this sample file')}</div><nav>${views.map((v,i)=>btn('view:'+v,I(['book-open','columns-2','history'][i],17)+v[0].toUpperCase()+v.slice(1),'tab '+(view===v?'active':''),'',view===v?'aria-current="page"':'')).join('')}</nav><div class="right">${tool('theme',root.dataset.theme==='dark'?'sun':'moon','Switch to '+(root.dataset.theme==='dark'?'light':'dark')+' mode · T')}${tool('settings','settings-2','Appearance and reading settings')}${btn('preview',I('eye',16)+'<span>Preview draft</span>','solid','Preview your sample draft')}</div></header>`
}
function footer(){
 return `<footer>${btn('welcome',I('book-open-check',16)+' Quick start','guide')}<i class="vline"></i><span class="footstatus">${I('hard-drive',15)} Offline sample</span><span class="centerlabel">${btn('templates',I('layers',15)+' Layout · '+layout+I('chevrons-up-down',13),'laybtn','Choose review layout')}</span><span class="spacer"></span>${btn('reset',I('rotate-ccw',14)+' Reset sample')}${btn('keys',I('keyboard',16)+' Shortcuts')}</footer>`;
}
function navigator(){
 return `<aside class="queue"><div class="qtop"><div class="row"><h2>Changes</h2>${btn('undo',I('undo-2',16),'tool','Undo last decision · Ctrl Z',undoStack.length?'':'disabled')}</div>
 <div class="row tally"><span>${done()} of 6 reviewed</span><b>${Math.round(done()/6*100)}%</b></div><div class="progress">${answers.map(a=>`<i class="${a?'filled':''}"></i>`).join('')}</div>
 <div class="switcher">${['All','Open','Conflicts'].map(f=>btn('filter:'+f.toLowerCase(),f+(f==='Conflicts'?' 2':''),filter===f.toLowerCase()?'on':'')).join('')}</div></div>
 <div class="qlist">${visible().map(i=>{let d=data[i];return btn('jump:'+i,`<span class="order">${answers[i]?I('circle-check',19):String(i+1).padStart(2,'0')}</span><span class="entry"><b>${d.title}</b><small>${answers[i]?'Kept · '+names[answers[i]]:conflict(d)?'<span class="amber">Needs a choice</span>':d.both?'Two edits':d.a?'Mekdes T.':'Daniel A.'}</small></span>${!answers[i]&&conflict(d)?I('circle-alert',16):i===current?I('chevron-right',16):''}`,'qitem '+(current===i?'selected ':'')+(answers[i]?'decided':''),'',current===i?'aria-current="step"':'')}).join('')||'<div class="empty">All changes reviewed.</div>'}</div>
 <div class="people"><div class="label">Reviewers</div>${['a','b'].map(k=>`<div class="person">${av(k)}<span>${k==='a'?'Mekdes Tesfaye':'Daniel Alemu'}</span><small>${data.filter(d=>d[k]).length} edits</small></div>`).join('')}</div></aside>`;
}
function plain(s){return s.replace(/[\[\]]/g,'')}
function mark(s,key){let n=0;return s.replace(/\[([^\]]+)\]/g,(_,t)=>`<mark class="${key==='both'?(n++===0?'a':'b'):key}">${t}</mark>`)}
let buildingPreview=false;
function para(i,source){
 const d=data[i],active=i===current;
 let k=source==='live'?(active&&pick||answers[i]||d.both&&'both'||(conflict(d)?'base':d.a?'a':'b')):source==='draft'?(answers[i]||'base'):source;
 let t=d[k]||d.base;
 let text=source==='draft'||source==='clean'?plain(t):!d[k]?plain(t):mark(t,k);
 if(source==='live'&&k==='base')text=plain(t);
 if(source==='live'&&!answers[i]&&!(active&&pick)&&conflict(d))text=mark(d.base,'conf');
 if(view==='compare'&&!buildingPreview){
 const other=source===left?right:left;
 const target=other==='draft'?(answers[i]||'base'):other;
 const actual=d[k]?k:'base';
 const different=d[target]?target:'base';
 const words=(str)=>plain(str).split(' ');
 const lhs=words(t),rhs=words(d[different]);
 if(lhs.join(' ')===rhs.join(' ')){text=plain(t)}
 else if(lhs.length===rhs.length){
 text=lhs.map((word,j)=>{
 if(word===rhs[j])return word;
 const m=word.match(/^(.*?)([.,:]?)$/);
 return mark('['+m[1]+']',actual==='both'?j<3?'a':'b':actual)+m[2];
 }).join(' ');
 }else{text=mark(t,actual)}
}
 let clickable=['live','base','a','b','draft'].includes(source)&&view!=='history'&&!buildingPreview;
 return `<div class="para ${active&&clickable?'target':''}" data-par="${i}" ${clickable?'data-do="jump:'+i+'"':''}>${clickable?btn('jump:'+i,answers[i]?I('check',14):i+1,'pin '+(answers[i]?'pdone':''),'Review '+d.title):''}${d.intro}${text}${d.end}</div>`
}
function paper(source='live',index=0){
 return `<article class="paper" style="--scale:${zoom/100}"><div class="running"><span>BALE &nbsp; / &nbsp; FIELD STUDIES</span><span>VOL. 04 &nbsp;·&nbsp; 2026</span></div><h1>Bale Mountains</h1><div class="subhead">Monitoring the Ethiopian wolf on the Sanetti Plateau</div><div class="landscape" role="img" aria-label="Blue ridgelines in the Bale Mountains beneath a red sun, an Ethiopian wolf on the right"></div>
 ${['Study design','Observations','Field logistics'].map((h,j)=>`<section><h3><span>0${j+1}</span>${h}</h3>${para(j*2,source)}${para(j*2+1,source)}</section>`).join('')}<div class="running end"><span>ETHIOPIA &nbsp; / &nbsp; OROMIA</span><span>FIELD REPORT &nbsp; 01</span></div></article>`
}
function zoomTools(){return `<div class="zoom">${btn('minus',I('minus',16),'tool','Smaller type',zoom<=80?'disabled':'')}${btn('zoomreset',zoom+'%','mono','Reset type size')}${btn('plus',I('plus',16),'tool','Larger type',zoom>=145?'disabled':'')}</div>`}
function steps(){return `<div class="step">${tool('prev','chevron-left','Previous change · K')}<span class="mono">${current+1} / 6</span>${tool('next','chevron-right','Next change · J')}</div>`}
function options(){
 let d=data[current];
 return ['base','a','b','both'].filter(k=>d[k]).map((k,i)=>btn('pick:'+k,`<span class="optop">${k==='both'?I('git-merge',16):k==='base'?I('file-text',16):av(k)}<b>${names[k]}</b><span class="spacer"></span><span class="radio">${I('check',13)}</span></span><span class="quote">${k==='base'?plain(d[k]):mark(d[k],k)}</span>`,'option '+(pick===k?'chosen':'')+' '+k,'','aria-pressed="'+(pick===k)+'"')).join('');
}
function inspector(){
 let d=data[current];
 return `<aside class="inspect"><div class="decHeader"><div class="row"><span class="label">Change ${String(current+1).padStart(2,'0')}</span>${steps()}</div><h2>${d.title}</h2><p>${d.note}</p></div><div class="optionlist">${options()}</div><div class="decBottom">${btn('apply',(answers[current]?'Update choice':pick==='both'?'Keep both edits':pick==='base'?'Keep original':'Keep selection')+I('arrow-right',17),'solid wide','',''+(!pick?'disabled':''))}${btn('next','Skip for now','wide skip')}</div></aside>`
}
function review(){
 if(layout==='Margin')return margin();
 if(layout==='Ledger'&&innerWidth>920&&!focusMode)return ledger();
 return `<div class="workspace read ${focusMode?'focus':''}">${navigator()}<section class="desk"><div class="bar"><div class="row"><span class="tinyDot"></span>Proposed text</div>${zoomTools()}${tool('focus',focusMode?'minimize-2':'maximize-2',focusMode?'Leave focus mode · F':'Focus on document · F')}</div><div class="scroll pageScroll">${paper()}</div></section>${inspector()}</div>`
}
function selectVersion(k,side){
 return `<label class="source">${k==='a'||k==='b'?av(k):I(k==='draft'?'git-merge':'file-text',18)}<b>${labels[k]}</b>${I('chevron-down',15)}<select aria-label="${side} document" data-select="${side}">${versions.map(x=>`<option value="${x}" ${k===x?'selected':''}>${labels[x]}</option>`).join('')}</select></label>`
}
function compare(){
 return `<div class="workspace compare"><div class="pairtop">${selectVersion(left,'left')}<div class="switchpair">${tool('swap','arrow-left-right','Swap documents')}</div>${selectVersion(right,'right')}<div class="extras">${zoomTools()}<i class="vline"></i>${steps()}</div></div><div class="panes">${[left,right].map((k,i)=>`<div class="scroll paired pageScroll ${i?'after':'before'}">${paper(k,i)}</div>`).join('')}</div><div class="pairfoot"><span>${I('link-2',16)} Synced scrolling</span><div class="row"><b>${data[current].title}</b><i class="vline"></i><span>${answers[current]?'Kept · '+names[answers[current]]:'Choose a version'}</span></div>${btn('decide','Review this change'+I('arrow-right',16),'solid')}</div></div>`
}
const notes={
 base:['Sent for review','Dec 12, 09:20','You','The copy both reviewers started from.'],
 a:['Field team edits','Dec 14, 14:36','Mekdes Tesfaye','Revised site count, survey route, duration, travel budget and handover day.'],
 b:['Research edits','Dec 15, 11:08','Daniel Alemu','Revised the season, observation period, habitat notes and travel budget.'],
 draft:['Working draft','This session','You','Your choices from the review. Unresolved passages use the original wording.']
};
function historyView(){
 const desc=notes[past],nv=versions.indexOf(past);
 const branches=`<svg class="branches" viewBox="0 0 1000 160" preserveAspectRatio="none" aria-hidden="true"><g fill="none" stroke-width="2.5"><path class="lineA" d="M103 80H200C257 80 241 36 306 36H484"/><path class="lineB" d="M103 80H200C257 80 241 124 306 124H484"/><path class="lineA" stroke-dasharray="5 5" d="M484 36H670C735 36 714 80 779 80H887"/><path class="lineB" stroke-dasharray="5 5" d="M484 124H670C735 124 714 80 779 80H887"/></g></svg>`;
 return `<div class="workspace trace"><div class="trhead"><div><span class="label">Bale Mountains.docx</span><h2>Version history</h2></div><div class="row badges"><span>3 saved copies</span><i class="vline"></i><span>1 working draft</span></div></div>
 <div class="mapbox">${branches}${versions.map((k,i)=>btn('past:'+k,`<span class="nodeicon">${k==='base'?I('file-text',20):k==='draft'?I('git-merge',20):av(k)}</span><span><b>${labels[k]}</b><small>${notes[k][1]}</small></span>`,'node '+k+(past===k?' active':''),'','aria-pressed="'+(past===k)+'"')).join('')}</div>
 <div class="trbody"><aside class="trinfo"><div class="label">Version 0${nv+1}</div><h2>${desc[0]}</h2><div class="row trperson">${av(past)} ${desc[2]}</div><p>${desc[3]}</p>
 <dl><dt>Saved</dt><dd>${desc[1]}</dd><dt>Changes</dt><dd>${past==='base'?'Starting point':past==='draft'?done()+' reviewed' :data.filter(d=>d[past]).length+' suggested'}</dd><dt>Storage</dt><dd>${past==='draft'?'Preview only':'On this device'}</dd></dl>
 ${btn('pastcompare',I('columns-2',16)+' Compare with '+(past==='base'?'draft':'original'),'solid wide')}${btn('restore',I('copy',16)+' Restore a copy…','outlined wide','',''+(past==='draft'?'disabled':''))}</aside>
 <div class="desk"><div class="bar"><span class="row">${I('eye',17)} ${labels[past]}</span>${zoomTools()}${tool('pastpreview','expand','View full page')}</div><div class="scroll pageScroll">${paper(past==='base'?'clean':past)}</div></div></div></div>`
}
function render(keep=false){
 root.classList.toggle('steady',keep);
 const offset=keep?$('.pageScroll')?.scrollTop:0;
 const active=document.activeElement?.dataset.do;
 const readTop=keep?$('.read,.margin')?.scrollTop:0;
 const inspectTop=keep?$('.inspect,.ledgerDec')?.scrollTop:0;
 const leftTop=keep?$('.qlist,.ledgerList')?.scrollTop:0;
 colors();
 app.innerHTML=header()+(view==='review'?review():view==='compare'?compare():historyView())+footer();
 if(keep&&active)app.querySelector('[data-do="'+active+'"]')?.focus({preventScroll:true});
 if(readTop&&$('.read,.margin'))$('.read,.margin').scrollTop=readTop;
 if(inspectTop&&$('.inspect,.ledgerDec'))$('.inspect,.ledgerDec').scrollTop=inspectTop;
 if(leftTop&&$('.qlist,.ledgerList'))$('.qlist,.ledgerList').scrollTop=leftTop;
 if(offset)$$('.pageScroll').forEach(e=>e.scrollTop=offset);
 if(view==='compare'){
 let syncing=false;
 $$('.paired').forEach(e=>e.onscroll=()=>{
 if(syncing)return;
 const other=$$('.paired').find(el=>el!==e);
 const pct=e.scrollTop/Math.max(1,e.scrollHeight-e.clientHeight);
 syncing=true;
 other.scrollTop=pct*(other.scrollHeight-other.clientHeight);
 requestAnimationFrame(()=>syncing=false);
 });
 }
}
function locate(soft=true){
 if(view==='history')return;
 $$('.pageScroll').forEach(e=>{
 const active=e.querySelector('.target'); if(!active)return;
 const rect=active.getBoundingClientRect(),zone=e.getBoundingClientRect();
 if(rect.top<zone.top+20||rect.bottom>zone.bottom-25||current===0){
 let t=current===0&&rect.bottom-rect.top+active.offsetTop<e.clientHeight-5?0:rect.top-zone.top+e.scrollTop-e.clientHeight*.35;
 e.scrollTo({top:Math.max(0,t),behavior:soft&&!reduce&&!matchMedia('(prefers-reduced-motion: reduce)').matches?'smooth':'instant'});
 }
 });
 $('.qitem.selected,.line.sel')?.scrollIntoView({block:'nearest'});
}
function go(i,keep=true){
 const changed=current!==Number(i);
 current=Number(i);pick=answers[current]|| (data[current].both?'both':conflict(data[current])?null:data[current].a?'a':'b');
 render(keep);locate();
 if(changed&&$('.inspect,.ledgerDec'))$('.inspect,.ledgerDec').scrollTop=0;
}
function next(by=1){
 let v=visible(); if(!v.length){filter='all';v=visible()}
 go(v[(Math.max(v.indexOf(current),0)+by+v.length)%v.length])
}
function show(v){
 filter='all';view=v;focusMode=false;render();if(current!==0)locate(false)
}
function undo(){
 const before=undoStack.pop();
 if(before){view='review';answers[before.i]=before.value;filter='all';go(before.i);say('Decision undone')}
}
function apply(){
 if(!pick)return;
 undoStack.push({i:current,value:answers[current]});answers[current]=pick;
 const pending=visible().filter(unresolved);
 let target=pending.find(i=>i>current)??pending[0];
 if(target===undefined){filter='all';target=answers.findIndex(a=>!a)}
 if(target===-1){render(true);popup('finished');return}
 go(target);say('Choice saved for this preview · Ctrl Z to undo');
}
function tourArt(step){
 return `<div class="tutorialArt phase${step}"><div class="orbit"></div><div class="orbit alt"></div>
 ${[0,1,2].map(j=>`<div class="sheet sheet${j}"><span class="minihead">${I('file-text',13)} <i></i></span><strong>Bale Mountains</strong><div class="smallprint"></div><i></i><i></i><i></i><i></i></div>`).join('')}
 <div class="seal">${I(['layers','git-branch','check-check'][step],28)}</div>
 </div>`
}
function popup(type){
 let title='',desc='',content='',cls='',submit='',icon='';
 if(type==='welcome'){tour=0;type='guide'}
 switch(type){
 case 'guide':{
 cls='intro';
 const t=[
 ['Start with one document','You sent a field report to two reviewers. Both edited the same sentence. Try combining their changes here. Your files stay untouched.','Next'],
 ['Compare their edits','Mekdes changed four sites to six. Daniel moved the visit from March to May. Select Combined to see both edits on the page.','Next'],
 ['Make your own draft','Choose Keep both edits to continue. When two people change the same word, you decide which version to keep. Check your work with Preview draft.','Try the sample']];
 [title,desc]=t[tour];icon=tourArt(tour);
 content=`<div class="introfoot"><span class="dots">${t.map((_,i)=>btn('stage:'+i,'',tour===i?'here':'','Step '+(i+1))).join('')}</span>
 ${tour?btn('stage:'+(tour-1),'Back','quiet'):btn('start','Skip guide','quiet')}${btn(tour===2?'start':'stage:'+(tour+1),t[tour][2]+I('arrow-right',16),'solid')}</div>`;
 break}
 case 'preview':case 'pastpreview':{
 cls='full';let sample=type==='preview';
 title=sample?'Draft preview':notes[past][0];desc=sample?(done()===6?'All six choices applied. This is a sample preview.':done()===5?'One unresolved change uses the original text.':(6-done())+' unresolved changes use the original text.'):'Read-only sample · '+notes[past][1];
 buildingPreview=true;content=`<div class="previewScroll">${paper(sample?'draft':past==='base'?'clean':past)}</div>`;buildingPreview=false;break}
 case 'templates':
 title='Review layouts';desc='Switch layouts without losing your place or decisions.';content=chooser();break;
 case 'settings':
 title='Reading preferences';desc='Try a different look. Your choices last until you close the sample.';
 content=`<div class="prefs"><h4>Appearance</h4><div class="row modes">${['auto','light','dark'].map((k,i)=>btn('mode:'+k,I(['monitor','sun','moon'][i],17)+['System','Light','Dark'][i],theme===k?'on':'')).join('')}</div>
 <h4>Accent</h4><div class="row modes">${['ink','forest','clay'].map((k,i)=>btn('tone:'+k,`<span class="swatch" style="background:${['#3453df','#067769','#b43f26'][i]}"></span>`+['Ink','Pine','Clay'][i],tone===k?'on':'')).join('')}</div>
 <div class="prefrow">Document type size ${zoomTools()}</div>${[['density','Compact change list',compact],['motion','Reduce motion',reduce]].map(([a,t,s])=>btn(a,t+'<span class="toggle"></span>','prefrow '+(s?'on':''),'','aria-pressed="'+s+'"')).join('')}</div>`;
 submit=btn('close','Done','solid');break;
 case 'info':title='Bale Mountains.docx';desc='A fictional research report for testing the DocGit interface. No documents are connected.';content='<dl><dt>Sample</dt><dd>Field studies · Vol. 04</dd><dt>Copies</dt><dd>Original + 2 returns</dd><dt>Storage</dt><dd>Memory only</dd></dl>';submit=btn('welcome','Quick start','solid');break;
 case 'keys':title='Keyboard shortcuts';content='<dl>'+[['Next / previous','J / K'],['Pick a version','1 – 4'],['Apply selection','Enter'],['Undo','Ctrl or ⌘ Z'],['Focus mode','F'],['Switch theme','T'],['Shortcuts','?'],['Close','Esc']].map(([k,v])=>'<dt>'+k+'</dt><dd><kbd>'+v+'</kbd></dd>').join('')+'</dl>';break;
 case 'reset':title='Restart the sample?';desc='This clears the six demo choices. Your reading preferences stay the same.';submit=btn('close','Cancel','quiet')+btn('confirmreset','Restart','solid');break;
 case 'finished':title='Review complete';desc='All six passages have a decision. Read the result in one piece.';submit=btn('close','Check choices','quiet')+btn('preview','Preview draft','solid');break;
 case 'restore':title='Restore a separate copy';desc='DocGit would save '+labels[past]+' as a new file and leave the current draft untouched.';content='<div class="restoreline">'+I('file-text')+' Bale Mountains — '+labels[past]+'.docx</div><small>Design preview only. No file will be created.</small>';submit=btn('close','Cancel','quiet')+btn('simrestore','Simulate restore','solid');break;
 }
 modal.dataset.kind=type;modal.className=cls;
 modal.innerHTML=icon+tool('close','x','Close','close')+`<div class="dialogbody">${type==='guide'?'<span class="label">Quick start &nbsp; / &nbsp; 0'+(tour+1)+' of 03</span>':''}<h2 id="modtitle">${title}</h2><p>${desc}</p>${content}${submit?'<div class="modalFoot">'+submit+'</div>':''}</div>`;
 if(!modal.open)modal.showModal();
 modal.querySelector('.solid:last-child')?.focus({preventScroll:true});
}
function action(command){
 const [op,v]=command.split(':');
 switch(op){
 case 'layout':
 layout=v;tone=['ink','forest','clay'][templates.indexOf(layout)];modal.close();show('review');break;
 case 'tocanvas':layout='Margin';tone='forest';show('review');break;
 case 'view':show(v);break;
 case 'theme':theme=root.dataset.theme==='dark'?'light':'dark';render(true);break;
 case 'mode':theme=v;render(true);popup('settings');break;
 case 'tone':tone=v;render(true);popup('settings');break;
 case 'density':case 'motion': if(op==='density')compact=!compact;else reduce=!reduce;render(true);popup('settings');break;
 case 'start':modal.close();filter='all';focusMode=false;view='review';go(0,false);break;
 case 'stage':tour=+v;popup('guide');break;
 case 'prev':next(-1);break;case 'next':next();break;
 case 'apply':apply();break;
 case 'pick':pick=v;render(true);locate();break;
 case 'jump':if(!visible().includes(+v))filter='all';go(+v);break;
 case 'filter':filter=v;go(visible().includes(current)?current:visible()[0]??0);break;
 case 'focus':focusMode=!focusMode;render(true);locate(false);break;
 case 'decide':show('review');break;
 case 'past':past=v;render();break;
 case 'pastcompare':left='base';right=past==='base'?'draft':past;show('compare');break;
 case 'plus':case 'minus':case 'zoomreset':zoom=op==='zoomreset'?100:Math.min(145,Math.max(80,zoom+(op==='plus'?5:-5)));render(true);if(modal.open)popup('settings');else if(current)locate(false);break;
 case 'swap':[left,right]=[right,left];render(true);break;
 case 'close':modal.close();break;
 case 'confirmreset':answers=data.map(()=>null);undoStack=[];modal.close();show('review');filter='all';go(0,false);break;
 case 'undo':undo();break;
 case 'simrestore':modal.close();say('Restore preview complete · No file created');break;
 default:popup(op);
 }
}
document.addEventListener('click',e=>{const b=e.target.closest('[data-do]');if(b)action(b.dataset.do)});
document.addEventListener('change',e=>{let s=e.target.dataset.select;if(!s)return;let c=e.target.value;
 if(s==='left'){if(c===right)right=left;left=c}else{if(c===left)left=right;right=c}render(true)});
document.addEventListener('keydown',e=>{
 if(modal.open||e.target.matches('select')||e.altKey)return;
 const k=e.key.toLowerCase();
 if(e.ctrlKey||e.metaKey){if(k==='z'){e.preventDefault();undo()}return}
 if(k==='t')action('theme');if(k==='?')popup('keys');
 if(view==='history')return;
 if(k==='j'||k==='k'){e.preventDefault();next(k==='j'?1:-1)}
 if(view==='review'){
 if(k==='f'||(k==='escape'&&focusMode))action('focus');
 if('1234'.includes(k)){const options=['base','a','b','both'].filter(x=>data[current][x]);if(options[+k-1]){action('pick:'+options[+k-1]);$('.chosen,.picked')?.focus({preventScroll:true})}}
 if(k==='enter'&&(!e.target.closest('button')||e.target.closest('[data-do^="pick:"]'))){e.preventDefault();apply()}
 }
});
pick='both';render();
if(p.has('welcome'))popup('welcome');if(p.has('settings'))popup('settings');
if(p.has('layouts'))popup('templates');
let wide=innerWidth>920;window.addEventListener('resize',()=>{if(wide!==(innerWidth>920)){wide=innerWidth>920;render(true)}});
