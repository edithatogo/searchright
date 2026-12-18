// SPDX-License-Identifier: Apache-2.0
import {entries,n,count,number,pmid} from './types.mjs'
import {estimate} from './yield.mjs'
const definitions = {
  25138334:['SCID','11 US programmes','SCID cases','newborns screened'],
  30683812:['SCID','California','SCID cases','newborns screened'],
  33607339:['SCID','Massachusetts','SCID cases','newborns screened'],
  28728811:['Pompe','Illinois','identified','newborns screened'],
  33073009:['Pompe','Missouri','identified','newborns screened'],
  33073007:['Pompe','California','classified including suspected late onset','newborns screened'],
  31074578:['X-ALD','Minnesota','identified males','all newborns screened'],
  35466195:['X-ALD','Pennsylvania','identified males','all newborns screened'],
  33920672:['X-ALD','California','identified males','all newborns screened'],
  39565987:['Carrier screening','Mackenzie','completed screening','enrolled couples'],
  29261177:['Carrier screening','Archibald','carriers','screened individuals'],
  33450092:['Carrier screening','Arjunan','partner completion unavailable at this denominator','all individuals']
}
const schema=`
CREATE TABLE screening (
  id TEXT PRIMARY KEY REFERENCES record(id), condition TEXT NOT NULL,
  site TEXT NOT NULL, scope TEXT NOT NULL, unit TEXT NOT NULL, outcome TEXT NOT NULL,
  denominator INTEGER, positive INTEGER, cases INTEGER, scale INTEGER NOT NULL,
  rate REAL, precision TEXT NOT NULL, wilson_low REAL, wilson_high REAL,
  caveat TEXT NOT NULL, UNIQUE(condition,site,scope)
) STRICT;
`
export function screening(db){
  db.exec(schema)
  const save=db.prepare('insert into screening values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)')
  function add(id,metadata,scope,denominator,cases,published,caveat,approx=false,positive=null,precision){
    const [condition,site,outcome,unit]=metadata
    const scale=condition==='Carrier screening'?100:100000
    precision??=cases===null?'unknown':approx?'approximate':'rounded'
    const v=estimate({id,denominator,cases,positive,precision,scale,published,approx})
    save.run(id,condition,site,scope,unit,outcome,denominator,positive,cases,scale,
      v.value,precision,v.lower,v.upper,caveat)
  }
  for(const [id,r] of entries(db,'cohorts')){
    const meta=definitions[pmid(r.PMID,r.source)]
    if(!meta)throw Error('Unknown cohort '+id)
    add(id,meta,'report',n(r.denominator),count(r.numerator),number(r.yield_per_100000_if_applicable),
      r.unit_and_limit,r.PMID==='33073009')
  }
  for(const [id,r] of entries(db,'sma')){
    const approx=r.screened_approx!==null
    if(approx===(r.screened_exact!==null))throw Error('Need exactly one SMA denominator')
    add(id,['SMA',r.jurisdiction,'confirmed or identified','newborns screened'],r.evidence_scope,
      n(r.screened_exact??r.screened_approx),count(r.confirmed_or_identified),number(r.yield_per_100000),
      r.locator_and_limit,approx,count(r.screen_positive_or_out_of_range),r.precision)
  }
  for(const [id,r] of entries(db,'mld')){
    add(id,['MLD','German pilot','identified','newborns screened'],r.record,
      n(r.screened),count(r.identified),number(r.per_100000),r.comment)
  }
}

// Keep the evidence editions separate. The two multi-state relationships are
// programme-level overlap risks only, without any claim about matched people.
export function cohortRelations(db){
  db.exec(`
  CREATE TABLE overlap (
    left_id TEXT REFERENCES screening(id), right_id TEXT REFERENCES screening(id),
    reason TEXT NOT NULL, PRIMARY KEY(left_id,right_id), CHECK(left_id <> right_id)
  ) STRICT;
  INSERT INTO overlap
  SELECT a.id,b.id,'alternate evidence scope for same cohort'
    FROM screening a JOIN screening b ON a.condition=b.condition
      AND a.site=b.site AND a.id<b.id;
  INSERT INTO overlap
  SELECT a.id,b.id,'umbrella and state programmes have overlapping screening windows'
    FROM screening a JOIN screening b ON a.condition=b.condition
    WHERE a.condition='SCID' AND a.site='11 US programmes' AND b.site IN ('California','Massachusetts');
  CREATE VIEW screening_changes AS
    SELECT a.condition,a.site,a.id AS first_id,b.id AS second_id,
      a.scope AS first_scope,b.scope AS second_scope,
      a.denominator AS first_n,b.denominator AS second_n,
      a.positive AS first_positive,b.positive AS second_positive,
      a.cases AS first_cases,b.cases AS second_cases,a.rate AS first_rate,b.rate AS second_rate
    FROM overlap o JOIN screening a ON a.id=o.left_id JOIN screening b ON b.id=o.right_id
    WHERE a.site=b.site;
  `)
}
export function auditCohorts(db,ids) {
  if(ids.length<2)throw Error('Choose at least two screening records')
  const select=db.prepare('SELECT * FROM screening WHERE id=?')
  const rows=ids.map(id=>{
    const r=select.get(id)
    if(!r)throw Error('Unknown screening id '+id)
    return r
  })
  const flags=new Set()
  if(new Set(ids).size<ids.length) flags.add('duplicate id')
  for(const col of ['condition','unit','outcome','scale'])
    if(new Set(rows.map(x=>x[col])).size>1)flags.add('different '+col)
  const overlaps=db.prepare('SELECT * FROM overlap ORDER BY left_id,right_id').all()
    .filter(r=>ids.includes(r.left_id)&&ids.includes(r.right_id))
  if(overlaps.length)flags.add('overlap risk')
  if(rows.some(x=>x.denominator===null || x.cases===null))flags.add('missing count')
  if(rows.some(x=>x.precision==='approximate'))flags.add('approximate denominator')
  return {flags:[...flags],overlaps,rows,decision:flags.size?'hold':'review',
    note:'No pooled prevalence calculated. Assess eligibility, overlap, screening method and period before combining cohorts.'}
}
