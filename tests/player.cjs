// Usage: node tests/player.cjs [path to Chromium or Chrome]
// Requires playwright-core. Only the tests use Node.
const { chromium } = require('playwright-core');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const fs = require('node:fs');
const { execFileSync } = require('node:child_process');
const assert = require('node:assert/strict');
const tmp = fs.mkdtempSync(path.join(require('node:os').tmpdir(),'lessonforge-'));
const exe = path.resolve(process.env.LESSONFORGE || (process.platform==='win32'?'lessonforge.exe':'target/release/lessonforge'));
const cli = (...args) => execFileSync(exe, args, {cwd:tmp});
const file = name => pathToFileURL(path.join(tmp,name)).href;
const errors=[];
let browser;
async function page(width=1280,height=820) {
  const p=await browser.newPage({viewport:{width,height}});
  p.setDefaultTimeout(5000);
  p.on('pageerror',e=>errors.push(e.message));
  p.on('request',req=>{ if (/^https?:/.test(req.url())) errors.push('Remote request '+req.url()); });
  return p;
}
const click=(p,sel,k=0)=>p.locator(sel).nth(k).click();
const next=p=>click(p,'.primary');
const title=p=>p.locator('h1').innerText();
const noOverflow=async p=>assert.ok(await p.evaluate(()=>document.body.scrollWidth<=innerWidth));
async function route(p,branch) {
  assert.equal(await title(p),'Reading a trail map');
  assert.ok(await p.locator('.visual img').evaluate(x=>x.naturalWidth>0));
  await noOverflow(p); await next(p);
  for (let k=0;k<3;k++) {
    await click(p,'.pin',k);
    assert.equal(await p.locator('.explain').nth(k).isVisible(),true);
    await noOverflow(p);
  }
  await next(p);
  await click(p,'.toggle',1);
  assert.match(await p.locator('.explain:visible').innerText(),/south shore/);
  await next(p);
  await click(p,'.choice',branch);
  assert.equal(await title(p),branch?'An earlier climb':'A gentle start');
  await next(p);
  assert.equal(await p.locator('.primary').isDisabled(),true);
}
async function attempt(p,correct,afterFirst) {
  await click(p,'label',correct?0:1);
  await next(p);
  assert.ok(await p.locator(correct?'#feedback.correct':'#feedback.wrong').isVisible());
  await noOverflow(p);
  if (afterFirst) await afterFirst();
  await next(p);
  await click(p,'label',0); await click(p,'label',1); await next(p);
  assert.ok(await p.locator('#feedback.correct').isVisible());
  await next(p);
  assert.equal(await p.locator('.score').innerText(),correct?'100%':'50%');
  assert.equal(await title(p),correct?'You passed':'Keep practising');
  await noOverflow(p);
}
function mock(data) {
  window.record=data;
  window.calls=[];
  window.API={
    LMSInitialize(){window.calls.push('init');return 'true'},
    LMSGetValue(key){return window.record[key]||''},
    LMSSetValue(key,value){window.record[key]=value;return 'true'},
    LMSCommit(){window.calls.push('commit');return 'true'},
    LMSFinish(){window.calls.push('finish');return 'true'}
  };
}
async function test() {
  browser=await chromium.launch({executablePath:process.argv[2]||'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
  cli('demo','demo');
  cli('-p','demo','build','--format','single');
  fs.copyFileSync(path.join(tmp,'demo/dist/course.html'),path.join(tmp,'only.html'));
  execFileSync('tar',['-xf','demo/dist/scorm.zip'],{cwd:tmp});
  for (const [width,source] of [[1280,'demo/dist/web/index.html'],[360,'only.html']]) {
    const p=await page(width);
    await p.goto(file(source));
    await route(p,0);
    await attempt(p,false,async()=>{
      await p.reload();
      assert.ok(await p.locator('#feedback.wrong').isVisible());
    });
    await next(p);
    await route(p,1);
    await attempt(p,true);
    await click(p,'.secondary');
    await click(p,'#outline');
    assert.equal(await p.locator('.row').count(),8);
    await click(p,'.row',7);
    assert.equal(await title(p),'You passed');
    await p.close();
    console.log('PASS',source,width,'px, both branches, offline resume, feedback, retry, review');
  }
  let p=await page();
  await p.addInitScript(mock,{});
  await p.goto(file('index.html'));
  await route(p,1);
  await attempt(p,true,async()=>{
    await p.evaluate(()=>window.dispatchEvent(new Event('pagehide')));
    const {data,calls}=await p.evaluate(()=>({data:window.record,calls:window.calls}));
    assert.equal(calls[0],'init');
    assert.equal(calls.at(-1),'finish');
    assert.ok(calls.includes('commit'));
    assert.ok(data['cmi.suspend_data'].length<=4096);
    assert.equal(data['cmi.core.exit'],'suspend');
    assert.equal(data['cmi.core.lesson_status'],'incomplete');
    assert.match(data['cmi.core.session_time'],/^\d{4}:\d\d:\d\d\.\d\d$/);
    // A fresh browser context must resume using only the LMS.
    const resumed=await page();
    await resumed.addInitScript(mock,data);
    await resumed.goto(file('index.html'));
    assert.equal(await title(resumed),'Where is the slope steepest?');
    assert.ok(await resumed.locator('#feedback.correct').isVisible());
    await next(resumed);
    await click(resumed,'label',2); await next(resumed); await next(resumed);
    let result=await resumed.evaluate(()=>window.record);
    assert.equal(result['cmi.core.lesson_status'],'failed');
    assert.equal(result['cmi.core.score.raw'],'50');
    await next(resumed);
    await route(resumed,0);
    await attempt(resumed,true);
    result=await resumed.evaluate(()=>window.record);
    assert.equal(result['cmi.core.lesson_status'],'passed');
    assert.equal(result['cmi.core.score.raw'],'100');
    assert.equal(result['cmi.core.exit'],'');
    await resumed.close();
  });
  await p.close();
  console.log('PASS SCORM mock, session time, suspend, resume, fail, retry and pass');
  cli('new','simple','--title','Plain course');
  cli('-p','simple','slide','</script><script>throw Error(1)</script>');
  cli('-p','simple','build','--format','scorm');
  execFileSync('tar',['-xf','simple/dist/scorm.zip','-C','simple'],{cwd:tmp});
  p=await page();
  await p.addInitScript(mock,{});
  await p.goto(file('simple/index.html'));
  assert.match(await title(p),/<script>/);
  await next(p);
  assert.equal(await p.evaluate(()=>window.record['cmi.core.lesson_status']),'completed');
  console.log('PASS ungraded completion and safe display of special characters');
  // A short synthetic video, recorded from a blank test canvas. No camera or microphone.
  const video = await p.evaluate(async()=>{
    const canvas=document.createElement('canvas');
    canvas.width=160;canvas.height=90;
    const ctx=canvas.getContext('2d');
    const stream=canvas.captureStream(0);
    const recorder=new MediaRecorder(stream,{mimeType:'video/webm;codecs=vp8'});
    const chunks=[];
    recorder.ondataavailable=e=>chunks.push(e.data);
    const data=new Promise(resolve=>recorder.onstop=async()=>resolve(Array.from(new Uint8Array(await new Blob(chunks).arrayBuffer()))));
    recorder.start();
    for(let i=0;i<16;i++) {
      ctx.fillStyle=i%2?'#245448':'#245449';
      ctx.fillRect(0,0,160,90);
      stream.getVideoTracks()[0].requestFrame();
      await new Promise(r=>setTimeout(r,95));
    }
    recorder.stop();
    return data;
  });
  const wav=Buffer.alloc(8044,128);
  wav.write('RIFF'); wav.writeUInt32LE(8036,4); wav.write('WAVEfmt ',8);
  wav.writeUInt32LE(16,16); wav.writeUInt16LE(1,20); wav.writeUInt16LE(1,22);
  wav.writeUInt32LE(8000,24); wav.writeUInt32LE(8000,28); wav.writeUInt16LE(1,32);
  wav.writeUInt16LE(8,34); wav.write('data',36); wav.writeUInt32LE(8000,40);
  fs.writeFileSync(path.join(tmp,'sample.wav'),wav);
  fs.writeFileSync(path.join(tmp,'clip.webm'),Buffer.from(video));
  fs.writeFileSync(path.join(tmp,'clip.vtt'),'WEBVTT\n\n00:00:00.000 --> 00:00:00.500\nDemo\n');
  cli('new','media-test');
  cli('-p','media-test','slide','A video','--video','clip.webm','--captions','clip.vtt');
  cli('-p','media-test','slide','An audio clip','--audio','sample.wav');
  cli('-p','media-test','build');
  cli('-p','media-test','build','--format','single');
  await p.close();
  for(const src of ['web/index.html','course.html']) {
    p=await page();
    await p.goto(file('media-test/dist/'+src));
    await p.waitForFunction(()=>document.querySelector('video').readyState>0);
    await p.waitForFunction(()=>document.querySelector('track').readyState===2);
    assert.equal(await p.evaluate(()=>document.querySelector('track').track.cues[0].text),'Demo');
    await next(p);
    await p.waitForFunction(()=>document.querySelector('audio').duration===1);
    await p.close();
  }
  console.log('PASS video, audio and WebVTT tracks in web and standalone HTML exports');
  assert.deepEqual(errors,[]);
}
test().catch(e=>{ console.error(e);process.exitCode=1; }).finally(async()=>{
  if (browser) await browser.close();
  fs.rmSync(tmp,{recursive:true,force:true});
});

