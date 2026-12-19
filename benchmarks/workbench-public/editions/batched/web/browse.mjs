// SPDX-License-Identifier: Apache-2.0
export function chooseCases(model,query,project,outcome){
 const norm=x=>x.normalize('NFKD').replace(/\p{M}/gu,'').toLowerCase().replace(/[‐‑‒–—]/g,'-')
 const terms=norm(query).split(/\s+/).filter(Boolean)
 return model.cases.filter(c=>{
   if(project&&c.project!==project||outcome&&c.native.outcome!==outcome)return false
   const corpus=norm([c.id,c.title,c.question,c.decision,c.rival,c.test,...c.details.flatMap(d=>[d.title,d.text]),model.projectNames[c.project],
     c.native.action,c.native.limit,c.native.observed,...(c.native.additional??[]).flatMap(s=>[s.url,s.locator,s.finding]),...c.sources.flatMap(s=>[s.id,s.locator,s.finding,s.url,s.kind])].join('\n'))
   return terms.every(t=>corpus.includes(t))
 })
}
export function browse(model,filter){
 const get=id=>document.getElementById(id)
 const el=(tag,text,cls)=>{
   const e=document.createElement(tag)
   if(cls)e.className=cls
   if(text!==undefined)e.textContent=text
   return e
 }
 const add=(parent,...items)=>{parent.append(...items);return parent}
 const link=(text,href)=>{
   const e=el('a',text)
   e.href=href
   e.target='_blank'
   e.rel='noopener noreferrer'
   return e
 }
 const setOptions=(key,items)=>{
   for(const [value,text] of Object.entries(items)){
     const option=el('option',text)
     option.value=value
     get(key).append(option)
   }
 }
 setOptions('outcome',model.outcomeNames)
 setOptions('project',model.projectNames)
 const {questions,documents,checked,anchors,projects}=model.counts
 get('summary').textContent=questions+' questions across '+projects+' projects  ·  '+documents+' direct document identifiers  ·  '+checked+' of '+anchors+' source entries used for comparison'
 get('basis').textContent=model.basis
 let active=''
 function article(c){
   const target=get('focus')
   target.replaceChildren()
   const title=el('h2',c?c.title:'No matching questions')
   title.id='title'
   if(!c){
     add(target,title,el('p','Try a shorter query or reset the filters.'))
     return
   }
   const r=c.native
   add(target,el('p',c.id+'   /   '+model.projectNames[c.project],'kicker'),title,el('p',c.question,'muted'),
     el('h3','Direct assessment'),el('p',c.decision,'lead'),
     el('h3','Strongest alternative'),el('p',c.rival),
     el('h3','What could change the conclusion'),el('p',c.test))
   const box=el('section',undefined,'review '+r.outcome)
   add(box,el('div',model.outcomeNames[r.outcome],'stamp'),el('h3','Workbench review'),el('p',r.observed),
     el('h4','Disposition'),el('p',r.action),el('h4','Limit'),el('p',r.limit),
     link('Open the four-question Workbench batch ↗',r.thread))
   if(r.additional?.length){
     box.append(el('h4','Further checks'))
     for(const s of r.additional) add(box,link(s.locator+' ↗',s.url),el('p',s.finding))
   }
   target.append(box)
   if(c.details.length){
     const section=el('details')
     section.append(el('summary','Inspect evidence links and calculations ('+c.details.length+')'))
     for(const d of c.details)add(section,el('h4',d.title),el('p',d.text))
     target.append(section)
   }
   const count=c.sources.filter(s=>s.checked).length
   add(target,el('h3','Source entries'),el('p',count+' of '+c.sources.length+' used to check the Workbench answer. The rest support the direct assessment.','muted'))
   const list=el('ol')
   for(const s of c.sources){
     const item=el('li')
     const head=el('p',undefined,'ref')
     add(head,el('span',s.id+'  /  '+s.kind),el('span',s.checked?'Compared':'Direct only',s.checked?'checked':''))
     add(item,head,link(s.locator+' ↗',s.url),el('p',s.finding),el('small',new URL(s.url).hostname+(s.groups.length?'  ·  '+s.groups.join(', '):'')+(s.prior.length?'  ·  Earlier source link':'') ))
     list.append(item)
   }
   add(target,list)
 }
 function render(){
   const data=filter(model,get('query').value,get('project').value,get('outcome').value)
   if(!data.some(c=>c.id===active))active=data[0]?.id??''
   get('found').textContent=data.length+' of '+questions+' questions'
   const list=get('list')
   list.replaceChildren()
   for(const c of data){
     const row=el('button')
     row.type='button'
     add(row,el('span',c.id+'  /  '+model.projectNames[c.project],'tag'),el('span',c.title))
     if(c.id===active)row.setAttribute('aria-current','true')
     row.addEventListener('click',()=>{
       active=c.id
       render()
       get('focus').focus({preventScroll:true})
       get('focus').scrollIntoView({block:'start'})
     })
     list.append(row)
   }
   article(data.find(c=>c.id===active))
 }
 get('query').addEventListener('input',render)
 for(const k of ['project','outcome'])get(k).addEventListener('change',render)
 get('clear').addEventListener('click',()=>{
   for(const k of ['project','outcome','query'])get(k).value=''
   active=''
   render()
   get('query').focus()
 })
 render()
}
