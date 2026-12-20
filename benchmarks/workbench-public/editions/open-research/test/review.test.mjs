// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {Script} from 'node:vm'
import {fetchCase} from '../lib/workspace.mjs'
import {reconcile,reviewFiles,researchPage} from '../lib/review.mjs'
import {chooseCases} from '../web/browse.mjs'
import {parse} from '../lib/csv.mjs'
const ids=['M1','R1','A1']
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0')
const cases=ids.map(fetchCase)
const mock=(id,i)=>({id,thread:'https://workbench.invalid/science/workbench/projects/'+uuid(i)+'/threads/'+uuid(i+3),
   outcome:['retained','qualified','unresolved'][i],observed:'Observed',action:'Check',limit:'Synthetic case',checked:[id+'-1']})
test('sort by case identity, align source checks and preserve direct-only facts',()=>{
 const rows=ids.map(mock)
 const first=reconcile(cases,rows)
 assert.equal(first.counts.checked,3)
 assert.equal(first.counts.anchors,cases.reduce((s,c)=>s+c.sources.length,0))
 assert.equal(first.counts.projects,3)
 assert.deepEqual(reconcile(cases.toReversed(),rows.toReversed()),first)
 const files=reviewFiles(first)
 assert.equal(parse(files['questions.csv']).records.length,3)
 const refs=parse(files['sources.csv']).records
 assert.equal(refs.filter(x=>x.usedInComparison==='yes').length,3)
 assert.equal(refs.find(x=>x.reference==='A1-2').usedInComparison,'no')
})
test('reject cross-project threads, blanks, duplicates, malformed sources and missing case rows',()=>{
 for(const f of [r=>r.pop(),r=>r[2].checked=['M1-1'],r=>r[0].outcome='unclear',
    r=>r[1].action=' ',r=>r[0].checked=[],r=>r[2].thread+='?unwanted=1',
    r=>r[1].thread=r[0].thread,r=>r[0].thread=r[0].thread.replace('workbench.invalid','labs.example.org'),
    r=>r[1].checked.push('R1-1')]){
   const rows=ids.map(mock)
   f(rows)
   assert.throws(()=>reconcile(cases,rows))
 }
})
test('hash-bound inline script treats pasted markup as text',()=>{
 const rows=ids.map(mock)
 rows[0].observed='Unexpected </script><script>alert(1)</script> & <b>data</b> $&'
 const page=researchPage(reconcile(cases,rows))
 assert.equal(page.split('<script>').length,2)
 assert.ok(!page.includes('<b>data'))
 const source=page.split('<script>')[1].split('</script>')[0]
 const digest=createHash('sha256').update(source).digest('base64')
 assert.ok(page.includes("script-src 'sha256-"+digest+"'"))
 assert.doesNotThrow(()=>new Script(source))
 assert.doesNotMatch(source,/innerHTML|localStorage|\.fetch\(|XMLHttpRequest|document\.write/)
})
test('case, punctuation, accent and combined project filters',()=>{
 const r=ids.map(mock)
 r[0].observed='Cohort naïve intention–to–treat'
 const data=reconcile(cases,r)
 const find=(q,p='',s='')=>chooseCases(data,q,p,s).map(c=>c.id)
 assert.deepEqual(find('NAIVE intention-to-treat'),['M1'])
 assert.deepEqual(find('mEiS 36.3','A','unresolved'),['A1'])
 assert.deepEqual(find('mEiS 36.3','M'),[])
 assert.deepEqual(find('SMA','R','qualified'),['R1'])
 assert.deepEqual(find('','R','retained'),[])
 assert.deepEqual(find('  '),['A1','M1','R1'])
})
test('extra locators remain separate from original evidence and are searchable',()=>{
 const rows=ids.map(mock)
 const x={url:'https://example.org/document',locator:'Table 2',finding:'Supplementary observation'}
 rows[0].additional=[x]
 const model=reconcile(cases,rows)
 assert.equal(model.counts.additional,1)
 assert.equal(model.counts.checked,3)
 assert.equal(chooseCases(model,'supplementary','M','').length,1)
 assert.deepEqual(parse(reviewFiles(model)['additional.csv']).records,[{question:'M1',...x}])
 x.url='javascript:void(0)'
 assert.throws(()=>reconcile(cases,rows))
})
