// SPDX-License-Identifier: Apache-2.0
import {array,fields,indexBy,integer,label,one,requireThat} from './core.mjs'

// For two subsets A and B inside a parent set of size n, all four membership
// cells follow from |A intersection B|. Tighten the Fréchet bounds only for
// explicitly sourced constraints. A count match never implies a roster match.
export function membership(x){
 fields(x,['id','parent','left','right','assumption'],['evidence','note'])
 label(x.id)
 const n=integer(x.parent,'parent size',1)
 requireThat(n<2**51,'Population too large')
 const pair=[x.left,x.right]
 for(const item of pair){
   fields(item,['label','n','source'])
   label(item.label);label(item.source)
   requireThat(integer(item.n)<=n,'Subset exceeds parent')
 }
 requireThat(x.left.label!==x.right.label,'Use distinct subset descriptions')
 const [a,b]=pair.map(s=>s.n)
 const relation=one(x.assumption,['unknown','left-within-right','right-within-left','disjoint','same'])
 if(relation!=='unknown')label(x.evidence,'link evidence')
 if(x.note!=null)label(x.note)
 let low=Math.max(0,a+b-n),high=Math.min(a,b)
 const base=[low,high]
 if(relation==='disjoint')high=0
 if(relation==='left-within-right'||relation==='same')low=Math.max(low,a)
 if(relation==='right-within-left'||relation==='same')low=Math.max(low,b)
 requireThat(low<=high,'Relationship impossible under parent and margins')
 const witness=k=>({both:k,leftOnly:a-k,rightOnly:b-k,neither:n-a-b+k})
 const symmetricDifference=[a+b-2*high,a+b-2*low]
 return {id:x.id,base,overlap:[low,high],symmetricDifference,union:[a+b-high,a+b-low],
   sameMembership:high===a&&high===b?(low===high?'forced':'possible'):'excluded',
   witnesses:{leastOverlap:witness(low),mostOverlap:witness(high)}}
}
export function checkApplications(applications,cases){
 indexBy(array(applications,'applications',1))
 const refs=indexBy(cases.flatMap(c=>c.records))
 return applications.map(x=>{
   const a=x.left.source,b=x.right.source
   requireThat(refs.has(a)&&refs.has(b),'Unrecognised reference')
   requireThat(a.split('-')[0]===b.split('-')[0],'Explain cross-study linkage separately')
   return {input:x,computed:membership(x)}
 })
}

// Reconstruct observed event risk and the sharp limits on a paired contrast
// when only pre/post binary margins and overlap are supplied. The procedure
// makes no missing-at-random or treatment-effect assumptions.
export function pairedRange(x){
 fields(x,['parent','left','right','overlap'])
 const n=integer(x.parent,'parent',1)
 requireThat(n<2**51,'Population too large')
 for(const k of ['left','right']){
   const a=fields(x[k],['n','events'])
   requireThat(integer(a.events)<=integer(a.n)&&a.n<=n,'Impossible binary margin')
 }
 const j=integer(x.overlap,'overlap')
 const a=x.left,b=x.right
 requireThat(j>=Math.max(0,a.n+b.n-n)&&j<=Math.min(a.n,b.n),'Impossible overlap')
 if(!j)return {paired:null,change:null,both:null,note:'No one was observed twice.'}
 const eventBounds=t=>[Math.max(0,t.events-(t.n-j)),Math.min(t.events,j)]
 const [al,ah]=eventBounds(a),[bl,bh]=eventBounds(b)
 const low=bl-ah,high=bh-al
 function witness(l,r){
   const both=Math.min(l,r)
   return {both,loss:l-both,gain:r-both,neither:j-Math.max(l,r),
     leftOnlyEvents:a.events-l,rightOnlyEvents:b.events-r}
 }
 return {paired:j,change:[low/j,high/j],countChange:[low,high],
  both:[Math.max(0,al+bl-j),Math.min(ah,bh)],gains:[Math.max(0,bl-ah),Math.min(bh,j-al)],
  losses:[Math.max(0,al-bh),Math.min(ah,j-bl)],witnesses:[witness(ah,bl),witness(al,bh)],
  note:'Paired risk change is later minus earlier among those measured twice. Marginal bounds on discordant counts need not be jointly attained.'}
}
