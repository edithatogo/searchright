// SPDX-License-Identifier: Apache-2.0
export function mount(packet,createReview){
 const model=createReview(packet)
 const el=id=>document.getElementById(id)
 const make=(tag,text)=>{
   const x=document.createElement(tag)
   if(text!==undefined)x.textContent=text
   return x
 }
 let dirty=false,pending=null
 function alertUser(message='',error=false){
   el('notice').dataset.error=error?'yes':'no'
   el('notice').textContent=message
 }
 const buttons=packet.questions.map((q,i)=>{
   const button=make('button',String(i+1))
   button.type='button'
   button.addEventListener('click',()=>move(i))
   return button
 })
 el('jump').replaceChildren(...buttons)
 function refresh(){
   const {active,response}=model.current(),s=model.progress()
   buttons.forEach((b,i)=>{
     if(i===active)b.setAttribute('aria-current','step')
     else b.removeAttribute('aria-current')
     b.dataset.state=s.states[i]
     b.setAttribute('aria-label','Claim '+(i+1)+', '+(s.states[i]==='abstain'?'unanswered':s.states[i]))
     b.textContent=(s.states[i]==='answered'?'✓ ':s.states[i]==='incomplete'?'• ':'')+(i+1)
   })
   el('progressText').textContent=s.answered+' of '+s.total+' answered'
   el('draftText').textContent=s.draft?s.draft+' incomplete':''
   el('progress').max=s.total
   el('progress').value=s.answered
   el('selected').textContent=response.evidence.length+' selected'
   el('prev').disabled=active===0
   el('next').textContent=active===s.total-1?'Review answers':'Next claim →'
   el('unanswered').disabled=!s.remaining
 }
 function changed(){
   dirty=true
   alertUser()
   refresh()
 }
 function render(focus=false){
   const {question,choices,response,active}=model.current()
   el('number').textContent='Claim '+(active+1)+' of '+packet.questions.length
   el('claim').textContent=question.claim
   el('facts').replaceChildren(...choices.map((f,i)=>{
     const l=make('label'),x=make('input'),t=make('span')
     l.className='fact'
     x.type='checkbox';x.checked=response.evidence.includes(f.id)
     t.append(make('b',String.fromCharCode(65+i)+'. '),document.createTextNode(f.text))
     x.addEventListener('change',()=>{model.toggle(f.id,x.checked);changed()})
     l.append(x,t)
     return l
   }))
   el('options').replaceChildren(...Object.entries(packet.guide).map(([key,desc])=>{
     const l=make('label'),x=make('input'),t=make('span')
     l.className='option'
     x.type='radio';x.name='answer';x.value=key
     x.checked=response.answer===key
     t.append(make('strong',key[0].toUpperCase()+key.slice(1)),make('small',desc))
     x.addEventListener('change',()=>{
       model.setAnswer(key)
       if(key==='abstain')for(const box of el('facts').querySelectorAll('input'))box.checked=false
       changed()
     })
     l.append(x,t)
     return l
   }))
   el('why').value=response.reason
   refresh()
   if(focus){
     el('claim').focus({preventScroll:true})
     el('number').scrollIntoView({block:'start'})
   }
 }
 function move(i){model.navigate(i);alertUser();render(true)}
 function reviewAnswers(){
   const x=model.progress()
   if(x.draft){move(x.firstDraft);alertUser('Choose a judgement, cite at least one relevant fact and explain your choice. Clear the evidence to abstain.',true)}
   else alertUser(x.answered+' answered and '+x.remaining+' abstentions. Save the answers to score them offline.')
   el('notice').scrollIntoView({block:'nearest'})
 }
 el('why').addEventListener('input',()=>{model.setReason(el('why').value);changed()})
 el('prev').addEventListener('click',()=>move(model.current().active-1))
 el('next').addEventListener('click',()=>{
   const {active}=model.current()
   if(active===packet.questions.length-1)reviewAnswers()
   else move(active+1)
 })
 el('unanswered').addEventListener('click',()=>{if(model.nextOpen()){alertUser();render(true)}})
 el('save').addEventListener('click',()=>{
   if(model.progress().draft){reviewAnswers();return}
   const payload=model.payload()
   const link=make('a')
   link.href=URL.createObjectURL(new Blob([JSON.stringify(payload,null,2)+'\n'],{type:'application/json'}))
   link.download='answers-'+packet.fingerprint.slice(0,10)+'.json'
   document.body.append(link);link.click();link.remove()
   setTimeout(()=>URL.revokeObjectURL(link.href),1000)
   alertUser('Download requested. Check the saved JSON file before closing or replacing these answers.')
 })
 function usePending(){
   try{
     model.restore(pending);dirty=false;render()
     alertUser('Saved answers loaded. Review the selection before continuing.')
   }catch(e){alertUser('Unable to load the saved answers. Check the file and question set.',true)}
   pending=null
 }
 el('open').addEventListener('click',()=>el('import').click())
 el('import').addEventListener('change',async e=>{
   const f=e.target.files[0]
   if(!f)return
   e.target.value=''
   try{
     if(f.size>2000000)throw Error()
     pending=JSON.parse(await f.text())
     if(dirty){
       el('confirm').returnValue='cancel'
       el('confirm').showModal()
     }else usePending()
   }catch{alertUser('Choose an exported JSON answer file smaller than 2 MB.',true)}
 })
 el('confirm').addEventListener('close',()=>{
   if(el('confirm').returnValue==='ok')usePending()
   else pending=null
 })
 el('version').textContent='Exercise '+packet.fingerprint.slice(0,12)
 render()
}
