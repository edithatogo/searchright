// SPDX-License-Identifier: Apache-2.0
// Low scores indicate less pain. "Response" means score STRICTLY below cut.
// Integer scale. Published means, if provided, use decimal half-up rounding.
import assert from 'node:assert/strict'
export function integer(x,min,max,label='integer'){
 assert.ok(Number.isSafeInteger(x)&&x>=min&&x<=max,'Out of range '+label)
 return x
}
export function bounds(n,max,cut,k){
 integer(n,1,1e6,'sample size');integer(max,1,1000,'scale maximum')
 integer(cut,1,max,'cut');integer(k,0,n,'response count')
 return [(n-k)*cut,k*(cut-1)+(n-k)*max]
}
export function sums(n,max,mean){
 integer(n,1,1e6);integer(max,1,1000)
 if(mean===undefined)return [0,n*max]
 assert.ok(typeof mean==='string'&&/^(0|[1-9]\d*)(\.\d{1,6})?$/.test(mean)&&Number(mean)<=max,'Pass the displayed mean as a decimal string')
 const q=10n**BigInt(mean.split('.')[1]?.length??0)
 const v=BigInt(mean.replace('.','')),d=2n*q
 const low=v===0n?0:Number(((2n*v-1n)*BigInt(n)+d-1n)/d)
 const high=Math.min(n*max,Number(((2n*v+1n)*BigInt(n)-1n)/d))
 assert.ok(low<=high,'No compatible integer total for this mean')
 return [low,high]
}
function witness(n,top,cut,k,sum){
 const runs=[]
 let rest=sum-(n-k)*cut
 for(const [size,lo,hi] of [[k,0,cut-1],[n-k,cut,top]]){
   if(!size)continue
   const take=Math.min(rest,size*(hi-lo))
   const base=lo+Math.floor(take/size),r=take%size
   runs.push({value:base,count:size-r})
   if(r)runs.push({value:base+1,count:r})
   rest-=take
 }
 assert.equal(rest,0)
 return {responders:k,total:sum,histogram:runs}
}
export function identify({n,top,cut,responders,mean}){
 bounds(n,top,cut,0)
 assert.ok(mean!==undefined||responders!==undefined,'Missing observed statistic')
 const [s,t]=sums(n,top,mean)
 // At least n - floor(t/cut) respondents. Each response reduces
 // the maximum possible total by top - (cut - 1).
 let l=Math.max(0,n-Math.floor(t/cut)),h=Math.min(n,Math.floor((n*top-s)/(top-cut+1)))
 if(responders!==undefined){
  integer(responders,0,n,'response count')
  l=Math.max(l,responders);h=Math.min(h,responders)
 }
 assert.ok(l<=h,'Incompatible response count and mean')
 const low=Math.max(s,bounds(n,top,cut,h)[0])
 const high=Math.min(t,bounds(n,top,cut,l)[1])
 return {n,responders:[l,h],risk:[l/n,h/n],sum:[low,high],mean:[low/n,high/n],
   witnesses:[witness(n,top,cut,h,low),witness(n,top,cut,l,high)]}
}
export function compare({top,cut,first,second}){
 const parse=x=>identify({...x,top,cut})
 const a=parse(first),b=parse(second)
 const diff=([l,h],[c,d])=>[l-d,h-c]
 return {first:a,second:b,meanDifference:diff(a.mean,b.mean),responseDifference:diff(a.risk,b.risk),
   scope:'First minus second at a common observation time. Marginal identification bounds on integer scores. No sampling uncertainty, baseline adjustment, attrition adjustment or cross-trial inference.'}
}
// Certificate for exactly equal arm means even if the counts differ.
export function equalMeans(x){
 const {first:a,second:b}=compare(x)
 function gcd(u,v){while(v)[u,v]=[v,u%v];return u}
 const g=gcd(a.n,b.n),u=a.n/g,v=b.n/g
 const low=Math.max(Math.ceil(a.sum[0]/u),Math.ceil(b.sum[0]/v))
 const high=Math.min(Math.floor(a.sum[1]/u),Math.floor(b.sum[1]/v))
 if(low>high)return null
 function make(side,total){
   const k=Math.max(side.responders[0],side.n-Math.floor(total/x.cut))
   assert.ok(k<=side.responders[1])
   return witness(side.n,x.top,x.cut,k,total)
 }
 return {commonRange:[low/g,high/g],numberOfCommonMeans:high-low+1,
   first:make(a,low*u),second:make(b,low*v)}
}
// All unobserved responses may be above or below cut. Do not condition
// a clinical interpretation on unobserved survival or rescue treatment.
export function attrition(x){
 const observed=compare(x)
 function limits(side,b){
   const n=integer(side.assigned,side.n,1e6,'assigned')
   const missing=n-side.n
   return {missing,risk:[b.responders[0]/n,(b.responders[1]+missing)/n],
     mean:[b.sum[0]/n,(b.sum[1]+x.top*missing)/n]}
 }
 const a=limits(x.first,observed.first),b=limits(x.second,observed.second)
 const range=k=>[a[k][0]-b[k][1],a[k][1]-b[k][0]]
 return {observed,possibleEquality:equalMeans(x),first:a,second:b,
  fullResponseDifference:range('risk'),fullMeanDifference:range('mean'),
  limit:'Sensitivity only. Assigning all missing outcomes to the score range is a hypothetical analysis, particularly if a score is undefined after death. Witness histograms are mathematical examples, never participant data.'}
}
