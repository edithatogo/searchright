// SPDX-License-Identifier: Apache-2.0
import {DatabaseSync} from 'node:sqlite'
import {inputs,digest} from './sources.mjs'
import {readFileSync,linkSync,mkdtempSync,rmSync} from 'node:fs'
import {dirname,join} from 'node:path'

const schema = `
PRAGMA foreign_keys=ON;
CREATE TABLE edition (
  input TEXT PRIMARY KEY, packet TEXT NOT NULL, file TEXT NOT NULL,
  sha256 TEXT NOT NULL UNIQUE CHECK(length(sha256)=64),
  row_count INTEGER NOT NULL CHECK(row_count>0)
) STRICT;
CREATE TABLE record (
  id TEXT PRIMARY KEY, input TEXT NOT NULL REFERENCES edition(input),
  ordinal INTEGER NOT NULL CHECK(ordinal>0),
  payload TEXT NOT NULL CHECK(json_valid(payload)),
  UNIQUE(input,ordinal)
) STRICT;
CREATE TABLE citation (
  id TEXT NOT NULL REFERENCES record(id), role TEXT NOT NULL, url TEXT NOT NULL,
  PRIMARY KEY(id,role)
) STRICT;
CREATE INDEX citation_url ON citation(url);
CREATE VIEW provenance AS
 SELECT id, packet, file, ordinal, sha256, payload FROM record JOIN edition USING(input);
`
const links = new Set(['source','additional_source','pubmed','FDA','EMA','verification',
                        'EMA_overview','FDA_crosscheck_or_locator'])
export function checkUrl(s) {
  const u = new URL(s)
  if (u.protocol!=='https:' || u.username || u.password) throw Error('Require public HTTPS citation')
  return s
}
function importFile(db,file) {
  db.prepare('insert into edition values (?,?,?,?,?)').run(file.key,file.edition,file.file,file.sha256,file.count)
  const save=db.prepare('insert into record values (?,?,?,?)')
  const cite=db.prepare('insert into citation values (?,?,?)')
  file.records.forEach((row,index)=>{
    const id=file.key+':'+(index+1)
    save.run(id,file.key,index+1,JSON.stringify(row))
    const sources=Object.entries(row).filter(([k,v])=>links.has(k)&&v)
    if(!sources.length)throw Error('Missing source '+id)
    for(const [role,url] of sources) cite.run(id,role,checkUrl(url))
  })
}
export function create(path=':memory:', dir, adapters=[]) {
  const files = inputs(dir)
  const db = new DatabaseSync(path)
  try {
    db.exec('BEGIN')
    db.exec(schema)
    for(const f of files)importFile(db,f)
    for(const load of adapters)load(db)
    if(db.prepare('pragma foreign_key_check').get())throw Error('Broken reference')
    if(db.prepare('pragma integrity_check').get().integrity_check!=='ok')throw Error('Integrity check failed')
    db.exec('COMMIT')
    db.exec('PRAGMA query_only=ON')
    return db
  }catch(e){db.close();throw e}
}
export function publish(path,dir,adapters){
  const tmp=mkdtempSync(join(dirname(path),'.catalog-'))
  const file=join(tmp,'work.db')
  try{
    const db=create(file,dir,adapters)
    db.close()
    const sha256=digest(readFileSync(file))
    linkSync(file,path) // Same filesystem. Never overwrite a prior edition.
    return {path,sha256}
  }finally{rmSync(tmp,{recursive:true,force:true})}
}
