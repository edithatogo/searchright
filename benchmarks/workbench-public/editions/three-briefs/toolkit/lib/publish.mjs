// SPDX-License-Identifier: Apache-2.0
import {mkdtempSync,rmSync,readFileSync,linkSync} from 'node:fs'
import {dirname,join} from 'node:path'
import {DatabaseSync} from 'node:sqlite'
import {compile,summary} from './database.mjs'
import {hash} from './data.mjs'
export function inspect(path){
  const db=new DatabaseSync(path,{readOnly:true})
  try{
    const integrity=db.prepare('pragma integrity_check').get().integrity_check
    const summaryRows=summary(db)
    const q=sql=>db.prepare(sql).get().n
    const records=q('select count(*) n from evidence')
    if(integrity!=='ok'||db.prepare('pragma foreign_key_check').get()||
       q('select count(*) n from overview')!==records||
       q('select count(*) n from evidence left join citation using(id) where url is null')||
       q('select count(*) n from edge e join partition x on e.a=x.id join partition y on e.b=y.id where e.binds=1 and x.family<>y.family'))
      throw Error('Invalid release')
    return {records,summary:summaryRows,sha256:hash(readFileSync(path)),integrity}
  }finally{db.close()}
}
export function saveNew(path,extra,links){
  const root=mkdtempSync(join(dirname(path),'.build-'))
  const tmp=join(root,'new.sqlite')
  try{
    compile(tmp,extra,links).close()
    const first=inspect(tmp)
    linkSync(tmp,path)
    if(hash(readFileSync(path))!==first.sha256)throw Error('Bytes changed during publication')
    return first
  }finally{rmSync(root,{recursive:true,force:true})}
}
