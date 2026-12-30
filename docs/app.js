// Replay of one 18-ply rollout line from the 19-piece handicap.
const GLYPH = {P:"歩",L:"香",N:"桂",S:"銀",G:"金",B:"角",R:"飛",K:"玉",
  "+P":"と","+L":"杏","+N":"圭","+S":"全","+B":"馬","+R":"竜"};
let moves = [], ply = 0;
function initial() {
  const b = Array(81).fill(null);
  const back = ["L","N","S","G","K","G","S","N","L"];
  back.forEach((k,i)=>{ b[72+i]={k,g:false}; });
  b[63+1]={k:"B",g:false}; b[63+7]={k:"R",g:false};
  for (let i=0;i<9;i++) b[54+i]={k:"P",g:false};
  b[4]={k:"K",g:true};
  return {board:b, hands:[{},{}]};
}
function sq(file,rank){ return rank*9+(9-file); }
function apply(pos, usi, gote) {
  const p = {board:pos.board.slice(), hands:[{...pos.hands[0]},{...pos.hands[1]}]};
  const me = gote?1:0;
  if (usi[1]==="*") {
    const kind=usi[0], to=sq(+usi[2], usi.charCodeAt(3)-97);
    p.hands[me][kind]--; p.board[to]={k:kind,g:gote};
  } else {
    const from=sq(+usi[0], usi.charCodeAt(1)-97), to=sq(+usi[2], usi.charCodeAt(3)-97);
    const piece=p.board[from]; p.board[from]=null;
    const cap=p.board[to];
    if (cap) { const base=cap.k.replace("+",""); p.hands[me][base]=(p.hands[me][base]||0)+1; }
    p.board[to]={k: usi.endsWith("+") && !piece.k.startsWith("+") ? "+"+piece.k : piece.k, g:gote};
  }
  return p;
}
function render() {
  let pos = initial();
  for (let i=0;i<ply;i++) pos = apply(pos, moves[i], i%2===0);
  const board = document.getElementById("board");
  board.innerHTML = "";
  pos.board.forEach(cell=>{
    const d=document.createElement("div"); d.className="square";
    if (cell) {
      const s=document.createElement("span");
      s.textContent=GLYPH[cell.k];
      if (cell.g) s.className="gote";
      if (cell.k.startsWith("+")) s.classList.add("promoted");
      d.appendChild(s);
    }
    board.appendChild(d);
  });
  const hand = h => Object.entries(h).filter(([,n])=>n>0)
    .map(([k,n])=>GLYPH[k]+(n>1?n:"")).join(" ") || "なし";
  document.getElementById("hands-gote").textContent = "上手持駒: "+hand(pos.hands[1]);
  document.getElementById("hands-sente").textContent = "下手持駒: "+hand(pos.hands[0]);
  document.getElementById("outcome").textContent =
    ply===moves.length ? "18手で詰み（rollout手順）" : ply+"手目 / "+moves.length+"手";
  const list=document.getElementById("moves"); list.innerHTML="";
  moves.forEach((m,i)=>{
    const s=document.createElement("span");
    s.textContent=(i+1)+". "+m;
    if (i===ply-1) s.className="current";
    list.appendChild(s);
  });
}
fetch("data.json").then(r=>r.json()).then(data=>{
  moves=data.moves; render();
});
document.getElementById("prev").onclick=()=>{ if(ply>0) ply--; render(); };
document.getElementById("next").onclick=()=>{ if(ply<moves.length) ply++; render(); };
