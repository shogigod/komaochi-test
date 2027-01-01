// Replay: 19-piece certificate line, or any of the 14
// 12-ply cooperative lines of the 10-piece handicap.
// Kanji piece faces: UWATE king is 玉, SHITATE king is 王.
const GLYPH = {P:"歩",L:"香",N:"桂",S:"銀",G:"金",B:"角",R:"飛",K:"王",
  "+P":"と","+L":"杏","+N":"圭","+S":"全","+B":"馬","+R":"龍"};
let moves = [], ply = 0, handicap = "19", line19 = [];
function initial() {
  const b = Array(81).fill(null);
  const back = ["L","N","S","G","K","G","S","N","L"];
  back.forEach((k,i)=>{ b[72+i]={k,g:false}; });
  b[63+1]={k:"B",g:false}; b[63+7]={k:"R",g:false};
  for (let i=0;i<9;i++) b[54+i]={k:"P",g:false};
  b[4]={k:"K",g:true};
  if (handicap==="10") for (let i=0;i<9;i++) b[18+i]={k:"P",g:true};
  return {board:b, hands:[{},{}]};
}
function sq(file,rank){ return rank*9+(9-file); }
function apply(pos, usi, uwate) {
  const p = {board:pos.board.slice(), hands:[{...pos.hands[0]},{...pos.hands[1]}]};
  const me = uwate?1:0;
  if (usi[1]==="*") {
    const kind=usi[0], to=sq(+usi[2], usi.charCodeAt(3)-97);
    p.hands[me][kind]--; p.board[to]={k:kind,g:uwate};
  } else {
    const from=sq(+usi[0], usi.charCodeAt(1)-97), to=sq(+usi[2], usi.charCodeAt(3)-97);
    const piece=p.board[from]; p.board[from]=null;
    const cap=p.board[to];
    if (cap) { const base=cap.k.replace("+",""); p.hands[me][base]=(p.hands[me][base]||0)+1; }
    p.board[to]={k: usi.endsWith("+") && !piece.k.startsWith("+") ? "+"+piece.k : piece.k, g:uwate};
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
      s.textContent=cell.k==="K"&&cell.g ? "玉" : GLYPH[cell.k];
      if (cell.g) s.className="uwate";
      if (cell.k.startsWith("+")) s.classList.add("promoted");
      d.appendChild(s);
    }
    board.appendChild(d);
  });
  const hand = h => Object.entries(h).filter(([,n])=>n>0)
    .map(([k,n])=>GLYPH[k]+(n>1?n:"")).join(" ") || "none";
  document.getElementById("hands-uwate").textContent = "UWATE hand: "+hand(pos.hands[1]);
  document.getElementById("hands-shitate").textContent = "SHITATE hand: "+hand(pos.hands[0]);
  document.getElementById("outcome").textContent =
    ply===moves.length ? "Checkmate in "+moves.length+" plies" : "Ply "+ply+" / "+moves.length;
  const list=document.getElementById("moves"); list.innerHTML="";
  moves.forEach((m,i)=>{
    const s=document.createElement("span");
    s.textContent=(i+1)+". "+m;
    if (i===ply-1) s.className="current";
    list.appendChild(s);
  });
}
function select(nextHandicap, nextMoves, label, button) {
  handicap=nextHandicap; moves=nextMoves; ply=0;
  document.getElementById("replay-label").textContent=label;
  document.querySelectorAll("#lines button, #strategy-lines button").forEach(b=>b.classList.toggle("selected", b===button));
  render();
  window.scrollTo({top:0, behavior:"smooth"});
}
fetch("data.json").then(r=>r.json()).then(data=>{
  line19=data.moves; moves=data.moves; render();
});
fetch("cooperative-12.json").then(r=>r.json()).then(data=>{
  const list=document.getElementById("lines");
  data.lines.forEach((line,i)=>{
    const li=document.createElement("li");
    const button=document.createElement("button");
    button.textContent=line;
    button.onclick=()=>select("10", line.split(" "),
      "10-piece handicap, cooperative line "+(i+1)+" of "+data.lines.length+": 12 plies to checkmate. UWATE cooperates; this is not a strategy.",
      button);
    li.appendChild(button); list.appendChild(li);
  });
});
// Representative 20-ply lines, one per first UWATE move,
// from the 1,619,897 strategy-fixed lines (SHITATE fixed
// to the certificate strategy, UWATE branching freely).
const STRATEGY_LINES = [
  "5a4a 2h7h 4a5b 7g7f 5b6c 7f7e 6c6d 7e7d 6d6e 7d7c+ 6e6d 7c7b 6d6e 7h7c+ 6e5d 8h3c+ 5d6e 7c8d 6e7f 3c6f",
  "5a4b 2h7h 4b5c 7g7f 5c6d 7f7e 6d6e 7e7d 6e6d 7d7c+ 6d6e 7c7b 6e6d 7h7c+ 6d6e 8h3c+ 6e5d 7c6b 5d4e 6b6e",
  "5a5b 2h7h 5b6c 7g7f 6c7d 7f7e 7d8e 7e7d 8e9e 7d7c+ 9e8e 7c7b 8e9e 7h7c+ 9e8e 8h3c+ 8e9e 3c6f 9e8e 7c8d",
  "5a6a 2h7h 6a7b 7g7f 7b8c 7f7e 8c9d 7e7d 9d9e 7d7c+ 9e8e 7c7b 8e9e 7h7c+ 9e8e 8h3c+ 8e9e 3c6f 9e8e 7c8d",
  "5a6b 2h7h 6b7c 7g7f 7c8d 7f7e 8d9e 7e7d 9e8e 7d7c+ 8e9e 7c7b 9e8e 7h7c+ 8e9e 8h3c+ 9e8e 3c5a 8e9e 7c8d",
];
STRATEGY_LINES.forEach(line=>{
  const li=document.createElement("li");
  const button=document.createElement("button");
  button.textContent=line;
  button.onclick=()=>select("19", line.split(" "),
    "19-piece handicap: representative 20-ply line against the fixed SHITATE certificate strategy, first UWATE move "+line.split(" ")[0]+". One of 1,619,897 such lines. The both-sides-optimal lines are not yet known; this line is not claimed to be one of them.",
    button);
  li.appendChild(button);
  document.getElementById("strategy-lines").appendChild(li);
});
document.getElementById("line-19").onclick=()=>select("19", line19,
  "19-piece handicap: one 20-ply line against the fixed SHITATE certificate strategy. The both-sides-optimal lines are not yet known; this line is not claimed to be one of them.",
  null);
document.getElementById("prev").onclick=()=>{ if(ply>0) ply--; render(); };
document.getElementById("next").onclick=()=>{ if(ply<moves.length) ply++; render(); };
