(() => {
'use strict';
const $ = id => document.getElementById(id);
const course = JSON.parse($('course-data').textContent);
const pages = course.pages, end = pages.length;
const key = document.body.dataset.key;
const storageKey = 'lessonforge/' + location.pathname + '/' + key;
const lmsMode = document.body.dataset.mode === 'scorm';
const ids = new Map(pages.map((p, i) => [p.id, i]));
ids.set('end', end);
const nextId = i => pages[i].next ? ids.get(pages[i].next) : i + 1;
const targets = i => pages[i].kind === 'branch' ? pages[i].items.map(x => ids.get(x.value)) : [nextId(i)];
const two = n => String(n).padStart(2,'0');
const mask = values => values.reduce((bits, n) => bits | (1 << (n-1)), 0);
const expected = i => mask(pages[i].correct);
const steps = Array(end+1).fill(0), shortest=steps.slice(), questions = steps.slice(), minimum = steps.slice();
for (let i=end-1; i>=0; --i) {
  const links = targets(i);
  const isQuiz = Number(pages[i].kind === 'quiz');
  steps[i] = 1 + Math.max(...links.map(j => steps[j]));
  shortest[i] = 1 + Math.min(...links.map(j => shortest[j]));
  questions[i] = isQuiz + Math.max(...links.map(j => questions[j]));
  minimum[i] = isQuiz + Math.min(...links.map(j => minimum[j]));
}
document.title = course.title;
document.documentElement.lang = course.lang;
document.body.dataset.theme = course.theme;
$('brand').textContent = course.brand;
$('course-title').textContent = course.title;

function node(tag, cls, text) {
  const el = document.createElement(tag);
  if (cls) el.className = cls;
  if (text != null) el.textContent = text;
  return el;
}
function button(label, cls, fn) {
  const el = node('button', cls, label);
  el.type = 'button';
  el.addEventListener('click', fn);
  return el;
}
function icon(d) {
  const ns='http://www.w3.org/2000/svg';
  const svg=document.createElementNS(ns,'svg');
  svg.setAttribute('viewBox','0 0 24 24');
  svg.setAttribute('aria-hidden','true');
  const path=document.createElementNS(ns,'path');
  path.setAttribute('d',d);
  svg.append(path);
  return svg;
}
const arrow = () => icon('M4 12h16m-7-7 7 7-7 7');
function primary(text,fn) {
  const el=button(text,'primary',fn);
  el.append(arrow());
  return el;
}
function warn(text) {
  $('notice').hidden=false;
  $('notice').textContent=text;
}
function discovery(w) {
  for (let i=0; w && i<16; i++) {
    try {
      if (w.API && typeof w.API.LMSInitialize === 'function') return w.API;
      if (w === w.parent) break;
      w=w.parent;
    } catch { break; }
  }
}
let api, finished=false, started=Date.now(), priorStatus='';
const ok = value => String(value).toLowerCase()==='true';
function lms(method,...args) {
  try {
    const result=api[method](...args);
    if (method!=='LMSGetValue' && !ok(result)) throw Error(method);
    return result;
  } catch {
    warn('The LMS could not save your progress. Keep this tab open and check your connection.');
  }
}
function connect() {
  api=discovery(window)||discovery(window.opener);
  if (!api || !ok(lms('LMSInitialize',''))) {
    api=null;
    warn('No LMS connection. You can preview this course, but scores will not be reported.');
    return;
  }
  priorStatus=lms('LMSGetValue','cmi.core.lesson_status')||'';
  return lms('LMSGetValue','cmi.suspend_data');
}
const blank=()=>({route:[0],at:0,answers:{},done:false});
function restore(raw) {
  if (!raw) return blank();
  try {
    // Store only decisions and submitted answers. Infer all linear pages.
    const [version,count,at,events,done] = JSON.parse(raw);
    if (version!==key || !Number.isInteger(count) || count<1 || count>end ||
        !Number.isInteger(at) || at<0 || at>count || typeof done!=='boolean' ||
        (at===count && !done) || !Array.isArray(events)) return blank();
    const out=blank();
    out.at=at; out.done=done;
    let cursor=0;
    for (let k=0;k<count;k++) {
      const i=out.route[k], p=pages[i];
      const hasNext=k+1<count || done;
      if (p.kind==='quiz') {
        const answer=events[cursor++];
        if (!Number.isInteger(answer) || answer<0 || answer>=2**p.options.length || (!answer && hasNext)) return blank();
        if (answer) out.answers[i]=answer;
      }
      if (hasNext) {
        const j=p.kind==='branch' ? targets(i)[events[cursor++]] : nextId(i);
        if (k+1<count && j<end) out.route.push(j);
        else if (j!==end || k+1<count) return blank();
      }
    }
    return out;
  } catch { return blank(); }
}
function encoded() {
  const events=[];
  state.route.forEach((i,k)=>{
    if (pages[i].kind==='quiz') events.push(state.answers[i]||0);
    if (pages[i].kind==='branch' && (k+1<state.route.length || state.done))
      events.push(targets(i).indexOf(state.route[k+1]??end));
  });
  return JSON.stringify([key,state.route.length,state.at,events,state.done]);
}
function readWeb() {
  try { return localStorage.getItem(storageKey); } catch { return null; }
}
let state=restore(lmsMode?connect():readWeb());
const here=()=>state.route[state.at]??end;
function score() {
  const graded=state.route.filter(i=>pages[i].kind==='quiz');
  const right=graded.filter(i=>state.answers[i]===expected(i)).length;
  const total=graded.length;
  const pct=total?Math.round(100*right/total):100;
  return {total,right,pct,pass:pct>=course.pass};
}
function save() {
  const data=encoded();
  if (!lmsMode) {
    try { localStorage.setItem(storageKey,data); }
    catch { warn('This browser is blocking local storage. Your place will be lost when you close the course.'); }
    return;
  }
  if (!api || finished) return;
  const set=(field,value)=>lms('LMSSetValue','cmi.core.'+field,String(value));
  if (data.length<=4096) lms('LMSSetValue','cmi.suspend_data',data);
  else {
    lms('LMSSetValue','cmi.suspend_data','');
    warn('This attempt is too large for SCORM 1.2 resume data. Complete it in this session.');
  }
  set('lesson_location',pages[here()]?.id??'end');
  const priorPass=['passed','completed'].includes(priorStatus);
  if (state.done && !priorPass) {
    const result=score();
    if (result.total) {
      set('score.min',0);
      set('score.max',100);
      set('score.raw',result.pct);
    }
    const status=result.total?(result.pass?'passed':'failed'):'completed';
    if (ok(set('lesson_status',status))) priorStatus=status;
  } else if (!priorPass && !state.done && priorStatus!=='incomplete') {
    if (ok(set('lesson_status','incomplete'))) priorStatus='incomplete';
  }
  set('exit',state.done?'':'suspend');
  lms('LMSCommit','');
}
window.addEventListener('pagehide',()=>{
  if (!api || finished) return;
  const t=Math.floor((Date.now()-started)/10);
  const duration=String(Math.floor(t/360000)).padStart(4,'0')+':'+two(Math.floor(t/6000)%60)+':'+two(Math.floor(t/100)%60)+'.'+two(t%100);
  lms('LMSSetValue','cmi.core.session_time',duration);
  save();
  lms('LMSFinish','');
  finished=true;
});
window.addEventListener('pageshow',event=>{
  if (lmsMode && event.persisted && finished) {
    started=Date.now(); finished=false; connect(); save();
  }
});
function go(at) {
  state.at=at;
  show();
}
function forward(j) {
  const k=state.at+1;
  if (state.done && state.route[k]!==j && !(j===end && k===state.route.length)) return;
  if (state.route[k]!==j) {
    state.route=state.route.slice(0,k);
    for (const id of Object.keys(state.answers)) {
      if (!state.route.includes(Number(id))) delete state.answers[id];
    }
    if (j===end) state.done=true;
    else state.route.push(j);
  }
  go(k);
}
function restart() {
  state=blank();
  $('drawer').close();
  show();
}
$('restart').onclick=()=>{
  if (confirm('Start again and clear your answers for this attempt?')) restart();
};
$('close').onclick=()=>$('drawer').close();
$('outline').onclick=()=>{
  const nav=$('contents');
  nav.replaceChildren();
  function row(i,k,locked) {
    const link=button(i===end?'Results':pages[i].title,'row',()=>{
      $('drawer').close(); go(k);
    });
    link.prepend(node('span','num',i===end?'✓':two(k+1)));
    if (k===state.at) link.setAttribute('aria-current','step');
    link.disabled=locked;
    nav.append(link);
  }
  state.route.forEach((i,k)=>row(i,k,false));
  let i=state.route.at(-1), k=state.route.length;
  if (state.done) row(end,k,false);
  else {
    while (pages[i].kind!=='branch' && nextId(i)!==end) {
      i=nextId(i); row(i,k++,true);
    }
    if (pages[i].kind==='branch') nav.append(node('p','muted','Choose a route to see the following pages.'));
  }
  $('drawer').showModal();
};
function bodyText(parent,text) {
  for (const paragraph of (text||'').split(/\n\s*\n/)) {
    if (!paragraph.trim()) continue;
    let list,block;
    for (const line of paragraph.split('\n')) {
      if (/^[-*] /.test(line)) {
        if (!list) { list=node('ul','copy'); parent.append(list); }
        list.append(node('li','',line.slice(2))); block=null;
      } else {
        if (!block) { block=node('p','copy');parent.append(block); }
        block.textContent+=(block.textContent?'\n':'')+line;list=null;
      }
    }
  }
}
const source = name => course.embedded?.[name] || 'media/'+name;
function media(p) {
  const frame=node('div','visual');
  let el;
  if (p.image) {
    el=node('img');
    el.onload=()=>frame.style.setProperty('--ratio',el.naturalWidth/el.naturalHeight);
    el.dataset.file=p.image;
    el.src=source(p.image); el.alt=p.alt;
  } else if (p.video) {
    el=node('video'); el.controls=true; el.playsInline=true;
    el.src=source(p.video);
    if (p.captions) {
      const t=node('track');t.kind='captions';t.srclang=course.lang;
      t.src=source(p.captions); t.default=true;el.append(t);
    }
  } else return null;
  el.onerror=()=>warn('This browser could not display a media file. Check the file and format.');
  frame.append(el);
  return frame;
}
function panels(p,copy,frame) {
  const group=node('div','panels'), panelButtons=[], pins=[];
  const select=index=>{
    panelButtons.forEach((b,k)=>{
      const active=k===index;
      b.setAttribute('aria-expanded',String(active));
      b.nextElementSibling.hidden=!active;
      if (pins[k]) pins[k].setAttribute('aria-pressed',String(active));
    });
  };
  p.items.forEach((item,k)=>{
    const panel=node('div','panel');
    const b=button(item.label,'toggle',()=>select(b.getAttribute('aria-expanded')==='true'?-1:k));
    b.setAttribute('aria-controls','panel-'+k);
    if (item.point) {
      b.prepend(node('span','num',k+1));
      const pin=button(String(k+1),'pin',()=>{
        select(k);
        if (b.nextElementSibling.getBoundingClientRect().bottom>innerHeight) b.scrollIntoView({block:'center'});
      });
      pin.setAttribute('aria-label',item.label);
      pin.setAttribute('aria-controls','panel-'+k);
      pin.style.left=item.point[0]+'%'; pin.style.top=item.point[1]+'%';
      frame.append(pin);pins.push(pin);
    }
    panelButtons.push(b);
    const desc=node('div','explain',item.value);
    desc.id='panel-'+k;
    panel.append(b,desc);group.append(panel);
  });
  select(-1);copy.append(group);
}
function choices(p,copy) {
  const links=node('div','choices');
  for (const opt of p.items) {
    const j=ids.get(opt.value);
    const b=button(opt.label,'choice',()=>forward(j));
    b.append(arrow());
    if (j===(state.route[state.at+1]??(state.done?end:null))) b.classList.add('selected');
    else if (state.done) b.disabled=true;
    links.append(b);
  }
  copy.append(links);
}
function quiz(p,i,copy,controls) {
  const multi=p.correct.length>1;
  const selected=state.answers[i]||0;
  const form=node('fieldset','quiz');
  form.append(node('legend','muted',multi?'Select all that apply.':'Select one answer.'));
  const inputs=[];
  const submit=primary('Check answer',()=>{
    const picked=mask(inputs.flatMap((input,k)=>input.checked?[k+1]:[]));
    if (!picked) return;
    state.answers[i]=picked;
    show();
    $('feedback').focus();
  });
  submit.disabled=true;
  p.options.forEach((text,k)=>{
    const opt=node('label','option');
    const field=node('input');
    field.type=multi?'checkbox':'radio'; field.name='answer';
    field.checked=Boolean(selected&(1<<k));
    field.disabled=Boolean(selected);
    field.onchange=()=>{submit.disabled=!inputs.some(x=>x.checked);};
    inputs.push(field);
    opt.append(field,node('span','',text));
    if (selected) {
      if (p.correct.includes(k+1)) {
        opt.classList.add('correct');
        opt.append(node('small','',field.checked?'Correct':'Missed'));
      } else if (field.checked) {
        opt.classList.add('wrong');
        opt.append(node('small','','Incorrect'));
      }
    }
    form.append(opt);
  });
  copy.append(form);
  if (selected) {
    const right=selected===expected(i);
    const response=node('div','feedback '+(right?'correct':'wrong'));
    response.id='feedback';response.tabIndex=-1;
    response.append(node('strong','',right?'Correct. ':'Not quite. '),document.createTextNode(p.feedback||'The correct answers are highlighted above.'));
    copy.append(response);
  } else controls.append(submit);
}
function results(main) {
  const {right,total,pass,pct}=score();
  const box=node('section','results');
  box.append(node('div','eyebrow',course.title));
  box.append(node('h1','',total?(pass?'You passed':'Keep practising'):'Course complete'));
  if (total) {
    box.append(node('div','score',pct+'%'));
    box.append(node('p','copy',right+' of '+total+' correct. Passing score: '+course.pass+'%.'));
  } else box.append(node('p','copy','You’ve reached the end of this lesson.'));
  if (api && pass) box.append(node('p','muted','You can now close this window to return to your LMS.'));
  const row=node('div','actions');
  row.append(button(total?'Review answers':'Review lesson','secondary',()=>go(total?state.route.findIndex(i=>pages[i].kind==='quiz'):0)));
  row.append(primary(pass?'Start again':'Try again',restart));
  box.append(row);
  main.append(box);
}
function coverInfo(copy) {
  const stats=node('div','stats');
  const size=steps[0]===shortest[0]?steps[0]:shortest[0]+'–'+steps[0];
  const length=node('span','',size+' '+(steps[0]===1?'page':'pages'));
  length.prepend(icon('M12 6q-5-3-10-1v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14'));
  stats.append(length);
  if (questions[0]) {
    const count=minimum[0]===questions[0]?questions[0]:minimum[0]+'–'+questions[0];
    const quiz=node('span','',count+(count===1?' question':' questions'));
    quiz.prepend(icon('M9 5H5v16h14V5h-4 M9 3h6v4H9Z M9 14l2 2 4-5'));
    stats.append(quiz);
  }
  copy.append(stats);
}
function show() {
  const main=$('main'), i=here(), p=pages[i];
  const progress=state.done?100:Math.floor(100*state.at/(state.at+steps[i]));
  document.querySelector('.ring').style.setProperty('--amount',progress+'%');
  $('percent').textContent=progress+'% complete';
  main.replaceChildren();
  if (i===end) results(main);
  else {
    const cover=i===0&&p.kind==='slide';
    const frame=media(p);
    const section=node('section','lesson '+(frame?'split ':'solo ')+(cover?'cover ':'')+p.kind);
    const copy=node('div','text');
    section.append(copy);
    if (frame) section.append(frame);
    const labels={slide:cover?'Course introduction':'Lesson '+two(state.at+1),branch:'Choose your path',
      hotspots:'Explore the image',reveal:'Explore',quiz:'Knowledge check'};
    copy.append(node('div','eyebrow',p.label||labels[p.kind]),node('h1','',p.title));
    bodyText(copy,p.body);
    if (p.audio) {
      const sound=node('audio'); sound.controls=true;sound.src=source(p.audio);
      sound.onerror=()=>warn('Audio could not be played. Check the file and format.');
      copy.append(sound);
    }
    const controls=node('div','actions');
    if (state.at>0) {
      const back=button('Back','back',()=>go(state.at-1));
      back.prepend(arrow());controls.append(back);
    }
    if (cover) coverInfo(copy);
    if (p.kind==='branch') choices(p,copy);
    if (p.kind==='reveal'||p.kind==='hotspots') panels(p,copy,frame);
    if (p.kind==='quiz') quiz(p,i,copy,controls);
    if (p.kind!=='branch' && (p.kind!=='quiz'||state.answers[i])) {
      const j=nextId(i);
      const label=j===end?(state.done?'See results':'Finish course'):cover?'Start lesson':'Continue';
      controls.append(primary(label,()=>forward(j)));
    }
    if (controls.childElementCount) copy.append(controls);
    main.append(section);
  }
  window.scrollTo(0,0);
  main.focus({preventScroll:true});
  save();
}
show();
})();
