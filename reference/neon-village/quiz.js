const eye=(B,x,y,z)=>{box(B,x,y,z,1,2,1,'night',{lit:'#0a1030',litA:1});B.put(x,y+1,z,'warm',{lit:'warm',litA:.95})};
const catHead=()=>{const B=centred(11,6);slab(B,0,0,0,11,6,'violet',{fill:1.9},2);for(let y=1;y<8;y++)slab(B,y===7?1:0,y,0,y===7?9:11,6,'violet',{fill:1.9},y===7?1:0);
  for(const[x,d]of[[0,1],[7,-1]]){box(B,x,8,2,4,1,3,'violet',{fill:2});box(B,x+(d>0?0:1),9,2,3,1,3,'violet',{fill:2});box(B,x+(d>0?0:2),10,2,2,1,2,'violet',{fill:2});for(const[i,j]of[[1,8],[2,8],[d>0?1:2,9]])Object.assign(B.get(x+i,j,4),{c:'pink',lit:'pink',litA:.8})}
  eye(B,2,4,5);eye(B,8,4,5);box(B,3,1,6,5,2,1,'warm',{fill:2.6,lit:'warm',litA:.55});box(B,5,3,6,1,1,1,'pink',{lit:'pink'});
  return blocks(B,{grid:.26,after(g,P,w){for(const s of[-1,1])for(const[y0,y1]of[[2.4,2.9],[1.6,1.6],[.8,.3]])neon(g,[P([s*2.6,y0,4.1]),P([s*7.2,y1,4.1])],'warm',w*.55,.9)},over:{turn:.28,up:12,pts:pts(B).concat([[-8,.3,4.1],[8,.3,4.1],[-8,2.9,4.1],[8,2.9,4.1]])}})};
const dogHead=()=>{const B=centred(11,6);for(let y=0;y<9;y++)slab(B,y===8?1:0,y,0,y===8?9:11,6,'amber',{fill:1.9},y===0?2:y===8?1:0);
  for(const x of[-2,11]){box(B,x,2,2,2,6,3,'wood',{fill:2.1});box(B,x===-2?0:9,8,2,2,1,3,'wood',{fill:2.1})}
  eye(B,2,5,5);eye(B,8,5,5);box(B,3,1,6,5,3,2,'warm',{fill:2.4,lit:'warm',litA:.62});box(B,4,3,8,3,1,1,'night',{lit:'#0a1030',litA:1});box(B,5,0,6,2,1,2,'coral',{lit:'coral',litA:.9});
  return blocks(B,{grid:.26,over:{turn:.28,up:12}})};
const mitten=()=>{const B=centred(11,4);flat(B,['..ccccc..','.ccccccc.','.ccccccc.','.ccccccc.','cwwwwwwcc','.ccccccccc','.cwwwwwcccc','.ccccccc.cc','.ccccccc...','aaaaaaaaa..','aaaaaaaaa..','aaaaaaaaa..'].map(r=>r),{c:['cyan',{fill:2.2,lit:'cyan',litA:.4}],w:['snow',{fill:3,lit:'snow',litA:.8}],a:shine('amber',.7)},0,0,0,3);return blocks(B,{grid:.28,over:{turn:.34,up:10}})};
const rod=()=>{const B=centred(12,3);const path=[[0,0],[1,1],[2,2],[3,3],[4,4],[5,5],[5,6],[6,7],[7,8],[8,9],[9,10],[10,10],[11,10]];
  path.forEach(([x,y],i)=>box(B,x,y,0,1,1,2,i<3?'wood':'amber',{fill:2.4,...(i>=3?{lit:'amber',litA:.55}:{})}));box(B,3,1,0,2,2,2,'violet',{fill:2.6,lit:'violet',litA:.7});
  return{turn:.25,up:10,pts:pts(B),draw(g,P,w){paint(g,P,[B],{w,grid:.28});neon(g,[P([5.5,11,1]),P([5.5,3,1])],'warm',w*.7);neon(g,[P([5.5,3,1]),P([5.5,1.6,1]),P([4.6,1,1]),P([3.8,1.8,1]),P([3.9,2.8,1])],'amber',w*1.3)}}};
const compass=()=>{const n=11,B=centred(n,4),m=5;for(let x=0;x<n;x++)for(let y=0;y<n;y++){const d=Math.hypot(x-m,y-m);if(d>5.4)continue;if(d>4.1){box(B,x,y,0,1,1,3,'amber',{fill:2.2,lit:'amber',litA:.6})}else box(B,x,y,0,1,1,2,'snow',{fill:2,lit:'#e8f0ff',litA:.55})}
  for(const[x,y]of[[8,8],[7,7],[6,6]])B.put(x,y,2,'coral',{lit:'coral',litA:.95});for(const[x,y]of[[2,2],[3,3],[4,4]])B.put(x,y,2,'cyan',{lit:'cyan',litA:.95});B.put(5,5,2,'gold',{lit:'gold'});for(const[x,y]of[[6,7],[7,6]])B.put(x,y,2,'coral',{lit:'coral',litA:.95});for(const[x,y]of[[3,4],[4,3]])B.put(x,y,2,'cyan',{lit:'cyan',litA:.95});
  box(B,4,11,1,3,1,1,'gold',{lit:'gold',litA:.85});box(B,4,12,1,1,1,1,'gold',{lit:'gold',litA:.85});box(B,6,12,1,1,1,1,'gold',{lit:'gold',litA:.85});box(B,4,13,1,3,1,1,'gold',{lit:'gold',litA:.85});
  return blocks(B,{grid:.24,over:{turn:.3,up:10}})};
const ice=stage=>{const n=9,B=centred(n,n),F=new Blocks(1,[-n/2,0,-n/2]);
  for(let x=0;x<n;x++)for(let y=0;y<n;y++)for(let z=0;z<n;z++){const ends=[x,y,z].filter(v=>v===0||v===n-1).length;if(ends===3)continue;B.put(x,y,z,'cyan',{fill:.75})}
  for(const[x,z,w,d]of[[1,1,7,7],[0,2,9,5],[2,0,5,9]])box(F,x,9,z,w,1,d,'warm',{fill:3,lit:'#efe6da',litA:.82});
  const crack=[[[4,8],[4,7],[5,6],[5,5],[4,4]],[[1,6],[2,5],[2,4],[3,3],[4,4],[5,3],[6,2],[6,1],[7,0]]];
  for(let s=0;s<stage;s++)for(const[x,y]of crack[s])B.put(x,y,n-1,'amber',{lit:s?'gold':'amber',litA:.95});
  if(stage>1)for(const[y,z]of[[7,6],[6,5],[5,5],[4,4]])B.put(n-1,y,z,'amber',{lit:'amber',litA:.9});
  return{turn:.45,up:20,pts:pts(B,F),draw(g,P,w){paint(g,P,[B],{w,grid:.2});paint(g,P,[F],{w,grid:.28});if(stage)halo(g,P([0,4,5]),w*14*stage,'amber',.25+.1*stage)}}};
Object.assign(THINGS,{'quiz-cat':[catHead(),150,3],'quiz-dog':[dogHead(),150,3],'quiz-mitten':[mitten(),110,3.5],'quiz-rod':[rod(),110,3.5],'quiz-compass':[compass(),110,3.5],'ice-block-0':[ice(0),150,3],'ice-block-1':[ice(1),150,3],'ice-block-2':[ice(2),150,3]});
