// The shell, Banada's money: a pink and violet scallop, round and soft among the square icons
// (Thomas picked "A", December 25, 2026). shell(small) -> { svg(width), ratio }.
const N='#070b1f',PINK='#ff8fc4',VIOLET='#b49cff';
const mix=(a,b,t)=>{const h=x=>[1,3,5].map(i=>parseInt(x.slice(i,i+2),16));return '#'+h(a).map((v,i)=>Math.round(v+(h(b)[i]-v)*t).toString(16).padStart(2,'0')).join('')};
const dim=c=>mix(N,c,.78);
const P=(cx,cy,r,deg)=>[cx+Math.cos(deg*Math.PI/180)*r,cy-Math.sin(deg*Math.PI/180)*r*.94];
const f=p=>p.map(v=>v.toFixed(1)).join(' ');
// the frame round the drawing, the same for both, so that the two lie exactly over each other
const BOX={x:2,y:66,w:252,h:172};

function shell(small){
  const w=small?15:8,cx=128,cy=214,r=120,n=5,from=166,to=14;
  const at=i=>P(cx,cy-r*.16,r*(i==0||i==n?.82:.9),from+(to-from)*i/n),top=i=>P(cx,cy-r*.16,r*1.16,from+(to-from)*(i+.5)/n);
  let o='';const path=(d,fill,stroke,sw=w)=>o+=`<path d="${d}" fill="${fill}"${stroke?` stroke="${stroke}" stroke-width="${sw}" stroke-linejoin="round" stroke-linecap="round"`:''}/>`;
  let fan=`M${f([cx-r*.26,cy])} L${f(at(0))}`;for(let i=0;i<n;i++)fan+=` Q${f(top(i))} ${f(at(i+1))}`;fan+=` L${f([cx+r*.26,cy])} Z`;
  path(fan,N,N,w+10);path(fan,dim(PINK));
  for(let i=0;i<n;i++)path(`M${f([cx,cy-r*.12])} L${f(at(i))} Q${f(top(i))} ${f(at(i+1))} Z`,dim(i%2?VIOLET:PINK));
  for(let i=1;i<n;i++)path(`M${f([cx,cy-r*.12])} L${f(at(i))}`,'none',PINK,w*.6);
  path(fan,'none',PINK);
  const hinge=`M${cx-r*.42} ${cy-r*.1} L${cx+r*.42} ${cy-r*.1} L${cx+r*.3} ${cy+r*.1} L${cx-r*.3} ${cy+r*.1} Z`;
  path(hinge,N,N,w+8);path(hinge,mix(N,VIOLET,.85),VIOLET);
  return {ratio:BOX.h/BOX.w,svg:px=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${BOX.x} ${BOX.y} ${BOX.w} ${BOX.h}" width="${px}" height="${Math.round(px*BOX.h/BOX.w)}"${small?'':' style="filter:drop-shadow(0 0 7px #ff8fc499)"'}>${o}</svg>`};
}
if(typeof module!='undefined')module.exports={shell};
