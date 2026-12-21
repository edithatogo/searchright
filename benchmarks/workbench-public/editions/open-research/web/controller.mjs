// SPDX-License-Identifier: Apache-2.0
// No answer key, no remote requests, no local persistence.
export function createReview(packet){
 const questions=packet.questions
 const facts=new Map(packet.cases.map(c=>[c.id,c.facts]))
 const empty=()=>questions.map(q=>({id:q.id,answer:'abstain',evidence:[],reason:''}))
 const rows=empty()
 let active=0
 const options=Object.keys(packet.guide)
 function navigate(i){
   if(!Number.isSafeInteger(i)||i<0||i>=rows.length)throw Error('No such question')
   active=i
 }
 const clean=text=>text.replace(/\s+/g,' ').trim()
 const copy=r=>({...r,reason:clean(r.reason),evidence:[...r.evidence]})
 function setAnswer(value){
   if(!options.includes(value))throw Error('Unknown classification')
   rows[active].answer=value
   if(value==='abstain')rows[active].evidence=[]
 }
 function toggle(id,checked){
   if(!facts.get(questions[active].case).some(f=>f.id===id))throw Error('Unrelated fact')
   const r=rows[active]
   const set=new Set(r.evidence)
   if(checked)set.add(id)
   else set.delete(id)
   r.evidence=[...set]
 }
 function setReason(value){
   if(typeof value!=='string'||value.length>1600)throw Error('Use at most 1,600 characters.')
   rows[active].reason=value
 }
 function state(r){
   if(r.answer==='abstain')return r.evidence.length?'incomplete':'abstain'
   return !r.evidence.length||!clean(r.reason)?'incomplete':'answered'
 }
 function current(){
   const question=questions[active]
   return {active,question,choices:facts.get(question.case),response:{...rows[active],evidence:[...rows[active].evidence]}}
 }
 function progress(){
   const states=rows.map(state)
   const remaining=states.filter(x=>x!=='answered').length
   return {states,total:states.length,answered:states.length-remaining,remaining,
     draft:states.filter(x=>x==='incomplete').length,firstDraft:states.indexOf('incomplete')}
 }
 function payload(){
   if(progress().draft)throw Error('Complete the unfinished answers or select Abstain to clear their citations.')
   return {fingerprint:packet.fingerprint,answers:rows.map(copy)}
 }
 function restore(input){
   if(input?.fingerprint!==packet.fingerprint||!Array.isArray(input?.answers)||input.answers.length!==rows.length)
     throw Error('Choose an answer file for this exact question set.')
   const incoming=new Map(input.answers.map(x=>[x.id,x]))
   const next=questions.map(q=>{
      const x=incoming.get(q.id)
      if(!x||!options.includes(x.answer)||typeof x.reason!=='string'||x.reason.length>1600||
         !Array.isArray(x.evidence)||new Set(x.evidence).size!==x.evidence.length||
         x.evidence.some(k=>!facts.get(q.case).some(f=>f.id===k))||state(x)==='incomplete')
        throw Error('Some answers or references do not match this exercise.')
      return {id:x.id,answer:x.answer,evidence:[...x.evidence],reason:x.reason}
   })
   rows.splice(0,rows.length,...next)
   active=Math.max(0,rows.findIndex(r=>state(r)!=='answered'))
 }
 function nextOpen(){
   for(let k=1;k<=rows.length;k++){
     const i=(active+k)%rows.length
     if(state(rows[i])!=='answered'){navigate(i);return true}
   }
   return false
 }
 return {navigate,current,progress,toggle,setReason,setAnswer,payload,restore,nextOpen}
}
