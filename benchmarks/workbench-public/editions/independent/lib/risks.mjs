// SPDX-License-Identifier: Apache-2.0
// Sharp finite-sample bounds for a single binary outcome with missing follow-up.
// Treatment contrasts are always first arm minus second arm.
import assert from 'node:assert/strict'

function count(n,max){
 assert.ok(Number.isSafeInteger(n)&&n>=0&&n<=max,'Invalid numerator or denominator')
 return n
}
export function arm({assigned,observed,events}){
 const n=count(assigned,50_000_000)
 assert.ok(n>0,'Zero assigned')
 const r=count(observed,n),y=count(events,r)
 return {assigned:n,observed:r,events:y,missing:n-r,
   observedRisk:r?y/r:null,fullRisk:[y/n,(y+n-r)/n]}
}
const keys=['endpoint','horizon','population','definition']
const tag=x=>{assert.ok(typeof x==='string'&&x.length>0&&x.trim()===x,'Missing analysis scope');return x}
export function compare(x){
 assert.equal(x.design,'parallel-binary','Require a parallel binary comparison')
 assert.equal(x.measure,'crude proportion','Cannot reconstruct time-to-event or adjusted estimates')
 keys.forEach(k=>tag(x[k]))
 assert.equal(x.arms.length,2)
 const [a,b]=x.arms.map(arm)
 const [lo,hi]=[a.events*b.assigned-(b.events+b.missing)*a.assigned,
   (a.events+a.missing)*b.assigned-b.events*a.assigned]
 const n=a.assigned*b.assigned
 return {arms:[a,b],riskDifference:[lo/n,hi/n],completeCase:
   a.observed&&b.observed?a.observedRisk-b.observedRisk:null,
   sign:hi<0?'negative':lo>0?'positive':hi===lo?'zero':'can reach or cross zero',
   limit:'Identification bounds conditional on the supplied counts. Sampling uncertainty and any additional biases are outside the calculation.'}
}
// Smallest number of adverse outcomes among people without follow-up in the
// initially lower-risk arm that erase the ordering if the other arm has none.
export function tippingPoint(x){
 const {arms:[a,b]}=compare(x)
 const gap=a.events*b.assigned-b.events*a.assigned
 if(gap===0)return {arm:null,events:0,reachable:true}
 const [i,s,t]=gap<0?[0,a,b]:[1,b,a]
 const ceil=Number((BigInt(Math.abs(gap))+BigInt(t.assigned)-1n)/BigInt(t.assigned))
 return {arm:i,events:ceil,reachable:ceil<=s.missing}
}
// Integer numerators compatible with a rounded percentage under half-up rounding.
export function compatible(n,pct){
 count(n,50_000_000)
 assert.ok(n&&typeof pct==='string'&&/^(?:0|[1-9]\d{0,2})(?:\.\d{1,6})?$/.test(pct)&&Number(pct)<=100,'Specify a percentage string between 0 and 100')
 const scale=10n**BigInt(pct.split('.')[1]?.length??0)
 const v=BigInt(pct.replace('.',''))
 const den=200n*scale
 const first=v===0n?0:Number(((2n*v-1n)*BigInt(n)+den-1n)/den)
 const last=Math.min(n,Number(((2n*v+1n)*BigInt(n)-1n)/den))
 return last<first?null:{first,last,count:last-first+1}
}
