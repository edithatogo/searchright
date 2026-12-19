// SPDX-License-Identifier: Apache-2.0
import {mkdirSync,writeFileSync,readFileSync,readdirSync,lstatSync} from 'node:fs'
import {join} from 'node:path'
import {DatabaseSync} from 'node:sqlite'
import {csv} from './csv.mjs'
import {digest} from './sources.mjs'
import {publish} from './store.mjs'
import {adapters,summary,trace,search} from './catalog.mjs'
const views={
  'catalog':'select * from catalog order by project,id',
  'citations':'select * from citation order by id,role',
  'review':'select * from review order by concern,id,detail',
  'trials':'select * from trial order by id',
  'connections':'select * from relations order by id,related,relation',
  'definitions':'select * from definition_comparison order by label,original,alternate',
  'screening':'select * from screening order by id',
  'scope-changes':'select * from screening_changes order by first_id,second_id',
  'medicines':'select * from timeline order by us_day,us'
}
const expected=['evidence.sqlite','summary.json','records.json',...Object.keys(views).map(k=>k+'.csv')].sort()
function snapshot(db){
  const data={'summary.json':JSON.stringify(summary(db),null,2)+'\n',
     'records.json':JSON.stringify(search(db).map(r=>trace(db,r.id)),null,2)+'\n'}
  for(const [name,sql] of Object.entries(views)){
    const q=db.prepare(sql)
    data[name+'.csv']=csv(q.columns().map(c=>c.name),q.all())
  }
  return data
}
function hashes(dir){
  for(const name of expected){
    if(!lstatSync(join(dir,name)).isFile())throw Error('Expected ordinary file '+name)
  }
  return expected.map(n=>digest(readFileSync(join(dir,n)))+'  '+n+'\n').join('')
}
export function validate(dir){
  if(JSON.stringify(readdirSync(dir).sort())!==JSON.stringify([...expected,'SHA256SUMS'].sort()))throw Error('Unexpected export inventory')
  if(hashes(dir)!==readFileSync(join(dir,'SHA256SUMS'),'utf8'))throw Error('Hash mismatch')
  const db=new DatabaseSync(join(dir,'evidence.sqlite'),{readOnly:true})
  try{
    if(summary(db).integrity!=='ok'||db.prepare('pragma foreign_key_check').get())throw Error('SQLite check failed')
    for(const [name,text] of Object.entries(snapshot(db)))
      if(readFileSync(join(dir,name),'utf8')!==text)throw Error('Database disagrees with '+name)
    return {files:expected.length,records:search(db).length,ok:true,manifest:digest(hashes(dir))}
  }finally{db.close()}
}
export function exportNew(db,dir){
  mkdirSync(dir,{mode:0o700})
  // An export is complete only when the manifest exists. Never remove an existing folder.
  try{
    const put=(n,s)=>writeFileSync(join(dir,n),s,{flag:'wx',mode:0o600})
    publish(join(dir,'evidence.sqlite'),undefined,adapters)
    for(const [n,s] of Object.entries(snapshot(db)))put(n,s)
    put('SHA256SUMS',hashes(dir))
    return validate(dir)
  }catch(e){
    throw Error('Incomplete export. Inspect the new directory. '+e.message)
  }
}
