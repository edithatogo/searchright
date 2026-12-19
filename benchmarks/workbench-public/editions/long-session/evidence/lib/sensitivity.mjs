// SPDX-License-Identifier: Apache-2.0
import {entries,number} from './types.mjs'
export function sensitivity(db){
  db.exec(`
  CREATE TABLE definition (
    id TEXT PRIMARY KEY REFERENCES record(id),
    parent TEXT NOT NULL REFERENCES trial(id),
    outcome TEXT NOT NULL,hr REAL NOT NULL,low REAL NOT NULL,high REAL NOT NULL,
    CHECK(low>0 AND low<=hr AND hr<=high),
    UNIQUE(parent,outcome)
  ) STRICT;
  CREATE VIEW definition_comparison AS
    SELECT t.label,a.id AS original,b.id AS alternate,a.hr AS first_hr,b.hr AS second_hr,
      a.low<=1 AND a.high>=1 AS first_includes_one,
      b.low<=1 AND b.high>=1 AS second_includes_one,
      a.outcome AS first_outcome,b.outcome AS second_outcome
    FROM definition a JOIN definition b ON a.parent=b.parent AND a.id<b.id
    JOIN trial t ON a.parent=t.id;
  `)
  const get=db.prepare("select id from trial where label=? and scope='primary'")
  const save=db.prepare('insert into definition values(?,?,?,?,?,?)')
  for(const [id,r] of entries(db,'renal')){
    const parent=get.get(r.trial)
    if(!parent)throw Error('No primary report for '+r.trial)
    save.run(id,parent.id,r.endpoint,number(r.HR),number(r.low95),number(r.high95))
  }
}
export function alternative(db) {
  return db.prepare('select * from definition_comparison order by label,original,alternate').all().map(r=>({
    ...r,first_includes_one:Boolean(r.first_includes_one),second_includes_one:Boolean(r.second_includes_one),
    note:'Same participants, multiple definition changes. Descriptive comparison only. No test of the difference.'}))
}
