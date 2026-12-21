// SPDX-License-Identifier: Apache-2.0
import {n,number,count,pmid,entries} from './types.mjs'
const schema=`
CREATE TABLE trial(
 id TEXT PRIMARY KEY REFERENCES record(id),
 pmid TEXT NOT NULL UNIQUE,
 label TEXT NOT NULL,
 collection TEXT NOT NULL,
 participants INTEGER CHECK(participants>0),
 basis TEXT NOT NULL CHECK(basis IN ('randomised','treated')),
 scope TEXT NOT NULL CHECK(scope IN ('primary','pooled')),
 outcome TEXT,
 measure TEXT,
 unit TEXT CHECK(unit IN ('participants','recurrent events','weight','text')),
 active INTEGER CHECK(active>=0),control INTEGER CHECK(control>=0),
 estimate REAL,low REAL,high REAL,
 note TEXT NOT NULL,
 CHECK ((estimate IS NULL AND low IS NULL AND high IS NULL) OR
   (estimate IS NOT NULL AND low IS NOT NULL AND high IS NOT NULL
      AND low<=estimate AND estimate<=high AND low>0)),
 CHECK ((active IS NULL)=(control IS NULL)),
 CHECK (unit<>'participants' OR participants IS NULL OR active+control<=participants)
) STRICT;
CREATE TABLE family(
 report TEXT REFERENCES trial(id), parent TEXT REFERENCES trial(id), PRIMARY KEY(report,parent)
) STRICT;
CREATE INDEX reverse_family ON family(parent);
`
const names=['CREDENCE','DAPA-CKD','EMPA-KIDNEY','LEADER','SUSTAIN-6','REWIND',
  'TOPCAT','PARAGON-HF','FINEARTS-HF','STEP 1','SURMOUNT-1','SURMOUNT-5']
const endpoints=[
  'Kidney loss (creatinine doubling), kidney failure or renal/CV death',
  'Kidney loss (50% eGFR decrease), kidney failure or renal/CV death',
  'Kidney progression (includes 40% eGFR decrease) or CV death',
  'MACE','MACE','MACE including death of unknown cause',
  'CV death, aborted arrest or HF hospitalisation',
  'Total HF hospitalisations and CV death','Total worsening HF events and CV death',
  'Weight change at 68 weeks','Weight change at 72 weeks','Weight change at 72 weeks']
export function trials(db){
  db.exec(schema)
  const trial=db.prepare('insert into trial values (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)')
  const link=db.prepare('insert into family values (?,?)')
  const orderedPmids=["30990260","32970396","36331190","27295427","27633186","31189511","24716680","31475794","39225278","33567185","35658024","40353578"]
  for(const [id,r] of entries(db,'trials')){
    const i=orderedPmids.indexOf(r.PMID)
    if(i<0)throw Error('Unknown trial PMID '+r.PMID)
    const unit={'HR':'participants','rate ratio':'recurrent events','weight change':'weight'}[r.measure]
    if(!unit)throw Error('Unrecognised effect type')
    trial.run(id,pmid(r.PMID,r.source),names[i],r.assignment,n(r.randomised_n_if_explicit),
      'randomised','primary',endpoints[i],r.measure,unit,count(r.active_events),count(r.control_events),
      number(r.estimate),number(r.lower_95),number(r.upper_95),r.definition_or_weight_results)
    link.run(id,id)
  }
  for(const [id,r] of entries(db,'pairs')){
    trial.run(id,pmid(r.pmid,r.source),r.report,'pair-'+r.pair,n(r.n),r.basis,'primary',
      null,null,'text',null,null,null,null,null,r.result+' | '+r.limit)
    link.run(id,id)
  }
}

// A pooled paper contributes links to parent studies, never a new population.
export function families(db){
  const trial=db.prepare('insert into trial values (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)')
  const link=db.prepare('insert into family values (?,?)')
  const parent=new Map()
  const rows=[...entries(db,'families')]
  for(const [id,r] of rows){
    const pooled=r.adds_independent_trial==='0'
    if(!['0','1'].includes(r.adds_independent_trial))throw Error('Unknown independence status')
    const size=n(r.randomised),arms=[n(r.drug_n),n(r.placebo_n)]
    if(arms.some(a=>a!==null)&&(!arms.every(Boolean)||arms[0]+arms[1]!==size))throw Error('Incorrect arm totals '+id)
    const events=[count(r.drug_events),count(r.placebo_events)]
    if(events.some((v,i)=>v!==null&&arms[i]!==null&&v>arms[i]))throw Error('Arm count exceeds N')
    trial.run(id,pmid(r.pmid,r.pubmed),r.report,r.drug,size,'randomised',
      pooled?'pooled':'primary',r.outcome,r.HR===null?null:'HR','participants',
      ...events,number(r.HR),number(r.CI95_low),number(r.CI95_high),r.locator_and_limit)
    if(!pooled){
      if(parent.has(r.report)||r.trial_membership!==r.report)throw Error('Duplicate or inconsistent parent')
      parent.set(r.report,{id,size,drug:r.drug})
    }
  }
  for(const [id,r] of rows){
    let sum=0
    for(const name of r.trial_membership.split(' + ')){
      const item=parent.get(name)
      if(!item||item.drug!==r.drug)throw Error('Unknown or mismatched parent '+name)
      link.run(id,item.id)
      sum+=item.size
    }
    if(sum!==n(r.randomised))throw Error('Pooled total does not reconcile')
  }
}
export function members(db,report){
  return db.prepare('SELECT t.id,t.label,t.participants FROM family f JOIN trial t ON t.id=f.parent WHERE f.report=? ORDER BY t.id').all(report)
}
