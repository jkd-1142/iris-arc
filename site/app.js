const el=id=>document.getElementById(id)
const repo=window.RELAYKIT_REPO
if(/^[a-zA-Z0-9-]+\/[a-zA-Z0-9_.-]+$/.test(repo)&&!repo.endsWith('/..')&&!repo.endsWith('/.')){
 el('github').href='https://github.com/'+repo
 el('github').hidden=false
 fetch('https://api.github.com/repos/'+repo,{referrerPolicy:'no-referrer'}).then(r=>r.json()).then(info=>{
  if(Number.isSafeInteger(info.stargazers_count)){
   el('stars').textContent='★ '+info.stargazers_count.toLocaleString('vi-VN')
   el('stars').hidden=false
  }
 }).catch(()=>{})
}
el('theme').onclick=()=>{
 const light=document.documentElement.classList.toggle('light')
 el('theme').textContent=light?'☾':'☼'
 el('theme').setAttribute('aria-pressed',String(light))
}
fetch('checks.json').then(r=>r.json()).then(data=>{
 if(Number.isInteger(data.passed)&&Number.isInteger(data.tests)){
  el('count').textContent=data.passed
  const total=document.createElement('span')
  total.textContent='/'+data.tests
  el('count').append(total)
 }
}).catch(()=>{})
const initial=el('output').innerHTML
el('target').onchange=()=>{
 el('owner').textContent=el('target').value
 el('avatar').textContent=el('target').selectedIndex?'△':'›_'
 el('output').innerHTML=initial
 el('play').textContent='▶  Chạy demo'
}
el('play').onclick=async()=>{
 const play=el('play'),target=el('target'),output=el('output')
 target.disabled=play.disabled=true
 el('demo').classList.add('running')
 play.textContent='Đang chạy…'
 output.textContent='❯ làm tiếp'
 for(const message of [target.value+' nhận việc · lượt 2','✓ 3/3 test đạt · verified']){
  await new Promise(done=>setTimeout(done,matchMedia('(prefers-reduced-motion: reduce)').matches?0:740))
  const line=document.createElement('div')
  line.textContent=message
  if(message.startsWith('✓'))line.className='green'
  output.append(line)
 }
 play.textContent='↻  Chạy lại'
 target.disabled=play.disabled=false
 el('demo').classList.remove('running')
}
document.querySelectorAll('.commands button').forEach(button=>{
 button.onclick=async()=>{
  const code=button.previousElementSibling
  try{await navigator.clipboard.writeText(code.textContent);button.textContent='Đã chép'}
  catch{const range=document.createRange();range.selectNodeContents(code);getSelection().removeAllRanges();getSelection().addRange(range);button.textContent='Ctrl + C'}
  setTimeout(()=>button.textContent='Sao chép',2000)
 }
})
