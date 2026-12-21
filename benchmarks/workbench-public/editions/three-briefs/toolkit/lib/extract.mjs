// SPDX-License-Identifier: Apache-2.0
import {csv} from './csv.mjs'
import {detail} from './database.mjs'
import {effects} from './effects.mjs'
import {writeFileSync,mkdirSync,readFileSync} from 'node:fs'
import {join} from 'node:path'
import {hash} from './data.mjs'
export function packageData(db){
 const files={}
 const emit=(name,rows)=>{
  if(!rows.length)throw Error('No records in '+name)
  files[name+'.csv']=csv(Object.keys(rows[0]),rows)
 }
 const query=sql=>db.prepare(sql).all()
 const rows=query('select * from overview order by project,id')
 emit('index',rows)
 emit('relationships',query('select * from edge order by a,b,reason'))
 emit('sources',query('select * from citation order by id,url'))
 emit('groups',query(`select family,fold,previous,count(*) members,
             group_concat(id,' | ' order by id) ids from overview group by family,fold,previous order by family`))
 emit('prior-effects',effects(db))
 emit('studies',rows.filter(r=>r.pmid).map(row=>{
    const r=detail(db,row.id),s=r.raw
    return {id:r.id,pmid:r.pmid,report:r.name,n:r.reported_n,basis:r.basis,
      description:s.result??s.typed?.note??null,review:r.review,source:r.links.find(u=>{try{return new URL(u).hostname==='pubmed.ncbi.nlm.nih.gov'}catch{return false}})}
 }))
 emit('decisions',rows.filter(r=>r.project==='atlas').map(row=>{
    const r=detail(db,row.id),s=r.raw
    const us=s.us??s.typed?.us_day??null,eu=s.eu??s.typed?.eu_day??null
    const gap=us&&eu?(Date.parse(eu)-Date.parse(us))/86400000:null
    return {id:r.id,label:r.name,substance:s.substance??s.typed?.substance,us,eu,eu_minus_us_days:gap,
      population:s.original_US??s.typed?.population,history:s.locator??s.typed?.later_event,
      review:r.review,FDA:s.FDA??s.payload?.FDA,EMA:s.EMA??s.payload?.EMA??s.payload?.EMA_overview}
 }))
 files['records.json']=JSON.stringify(rows.map(x=>detail(db,x.id)),null,2)+'\n'
 return files
}
export function output(db,path){
 const files=packageData(db)
 mkdirSync(path,{mode:0o700})
 const sums=[]
 for(const name of Object.keys(files).sort()){
  const p=join(path,name)
  writeFileSync(p,files[name],{flag:'wx',mode:0o600})
  const sha=hash(readFileSync(p))
  if(sha!==hash(files[name]))throw Error('Save failed '+name)
  sums.push(sha+'  '+name)
 }
 writeFileSync(join(path,'SHA256SUMS'),sums.join('\n')+'\n',{flag:'wx',mode:0o600})
 return {files:sums.length,manifest:hash(readFileSync(join(path,'SHA256SUMS')))}
}
