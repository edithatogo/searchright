// SPDX-License-Identifier: Apache-2.0
import {DatabaseSync} from 'node:sqlite'
import {graph,baseLinks} from './graph.mjs'
import {loadFiles,records} from './data.mjs'
const schema=`
PRAGMA foreign_keys=ON;
CREATE TABLE evidence(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, project TEXT NOT NULL,
  kind TEXT NOT NULL, pmid TEXT, reported_n INTEGER, basis TEXT, review TEXT,
  sha256 TEXT NOT NULL CHECK(length(sha256)=64), ordinal INTEGER NOT NULL,
  raw TEXT NOT NULL CHECK(json_valid(raw))
) STRICT;
CREATE TABLE citation(
  id TEXT REFERENCES evidence, url TEXT NOT NULL, PRIMARY KEY(id,url)
) STRICT;
CREATE TABLE edge(
  a TEXT REFERENCES evidence, b TEXT REFERENCES evidence, reason TEXT NOT NULL,
  binds INTEGER NOT NULL CHECK(binds IN (0,1)), PRIMARY KEY(a,b,reason), CHECK(a<b)
) STRICT;
CREATE TABLE partition(
  id TEXT PRIMARY KEY REFERENCES evidence, family TEXT REFERENCES evidence,
  fold INTEGER NOT NULL CHECK(fold BETWEEN 0 AND 4),
  previous INTEGER NOT NULL CHECK(previous IN (0,1))
) STRICT;
CREATE VIEW neighbor AS
  SELECT a id,b related,reason,binds FROM edge
  UNION ALL SELECT b,a,reason,binds FROM edge;
CREATE VIEW overview AS
  SELECT e.id,e.name,project,kind,pmid,reported_n,basis,review,family,fold,previous,
  CASE WHEN e.id LIKE 'current/%' AND previous=0 THEN 1 ELSE 0 END AS new_group_candidate
  FROM evidence e JOIN partition USING(id);
CREATE INDEX by_pmid ON evidence(pmid);
CREATE INDEX by_group ON partition(family);
CREATE INDEX by_source ON citation(url);
`
export function compile(path=':memory:',batch=null,links=[]){
  const rows=records(loadFiles(),batch),g=graph(rows,[...baseLinks,...links])
  const db=new DatabaseSync(path)
  try{
    db.exec('BEGIN')
    db.exec(schema)
    const put=db.prepare('insert into evidence values(?,?,?,?,?,?,?,?,?,?,?)')
    const cite=db.prepare('insert into citation values(?,?)')
    for(const r of rows){
      put.run(r.id,r.name,r.project,r.kind,r.pmid,r.displayN,r.basis,r.issue,r.sha,r.ordinal,JSON.stringify(r.raw))
      for(const url of r.refs)cite.run(r.id,url)
    }
    const connect=db.prepare('insert into edge values(?,?,?,?)')
    for(const e of g.edges)connect.run(e.left,e.right,e.reason,Number(e.bind))
    const group=db.prepare('insert into partition values(?,?,?,?)')
    for(const b of g.buckets)for(const id of b.ids)group.run(id,b.key,b.fold,Number(b.seenBefore))
    if(db.prepare('pragma foreign_key_check').get()||db.prepare('pragma integrity_check').get().integrity_check!=='ok')
      throw Error('Database integrity')
    db.exec('COMMIT')
    db.exec('pragma query_only=on')
    return db
  }catch(e){db.close();throw e}
}
export function summary(db){
  return db.prepare(`select project,count(*) as records,count(distinct family) as groups_seen,
    count(distinct case when new_group_candidate then family end) as candidate_new_groups,
    count(review) as annotated from overview group by project order by project`).all()
}
export function detail(db,id){
  const row=db.prepare('select * from overview join evidence using(id) where id=?').get(id)
  if(!row)throw Error('Unknown record '+id)
  return {...row,raw:JSON.parse(row.raw),
    links:db.prepare('select url from citation where id=? order by url').all(id).map(x=>x.url),
    related:db.prepare('select related,name,reason,binds from neighbor join evidence on related=evidence.id where neighbor.id=? order by related,reason').all(id),
    group:db.prepare('select id,name from overview where family=? order by id').all(row.family)}
}
export function find(db,words){
  const terms=words.map(w=>w.toLowerCase().trim()).filter(Boolean)
  const where=terms.map(()=>`instr(lower(id||' '||project||' '||name||' '||raw),?)>0`).join(' AND ')
  return db.prepare('select id,name,kind,reported_n,basis,family from evidence join partition using(id)'+
     (where?' where '+where:'')+' order by id').all(...terms)
}
