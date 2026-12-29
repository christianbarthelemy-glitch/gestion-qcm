
const aff=location.search.includes('grand')?'grand':'petit';const V=location.search.slice(1).split('&');
const F=HTMLElement.prototype.focus;if(V.includes('sansfocus'))HTMLElement.prototype.focus=function(){if(this.matches('[role=dialog]'))return;F.call(this)};
let vu=null;
new MutationObserver(()=>{const e=document.querySelector('.fenetre');if(!e||e===vu)return;vu=e;const v=e.parentElement;
 if(V.includes('sansrole')){e.removeAttribute('role');e.removeAttribute('aria-modal')}
 if(V.includes('sanstab'))e.removeAttribute('tabindex');
 if(V.includes('corps'))document.body.append(v);
 if(V.includes('bloc'))v.style.display='block';
 if(V.includes('absolu'))v.style.position='absolute';
 if(V.includes('tard'))setTimeout(()=>e.append('fin'),2000);
 if(V.includes('texte'))setTimeout(()=>{const x=document.createElement('span');x.textContent='.';e.append(x);setTimeout(()=>x.remove(),300)},300);
 if(V.includes('occupe')){v.setAttribute('aria-busy','true');setTimeout(()=>v.removeAttribute('aria-busy'),300)}
 if(V.includes('rattache'))setTimeout(()=>v.parentNode.insertBefore(v,v.nextSibling),2000);
 if(V.includes('montre'))setTimeout(()=>{v.style.display='none';setTimeout(()=>v.style.display='',300)},1500);
}).observe(document,{subtree:true,childList:true});
if(V.includes('secoue'))setInterval(()=>{document.title='t'+Date.now()},1000);

 const dom=[{id:1,nom:'Réseaux informatiques et télécommunications',description:''},{id:2,nom:'Python',description:''}];
 const en=["Quel appareil relie plusieurs réseaux entre eux ?","Que fait ce programme ?\n\nfor i in range(3):\n    print(\"une ligne de code assez longue pour dépasser largement\", i)","Quelles commandes affichent la configuration réseau d'un poste sous Linux, parmi les propositions suivantes, sans droits particuliers ?"];
 const R=[];for(let i=1;i<=60;i++)R.push({id:i,numero:i,domaine_id:i%2+1,niveau:i%3+1,type_question:i%2?'unique':'multiple',enonce:en[i%3],active:i%7!=0,modifie_le:'',nb_reponses:4,nb_images:i%5==0?1:0,base:i%2?'Linux.db':'Python_NSI_Premiere.db',base_uid:i%2+1,propositions:['a']});
 const bases=[{chemin:'/x/Linux.db',nom:'Linux.db',uid:2,travail:true,questions:30},{chemin:'/x/Python_NSI_Premiere.db',nom:'Python_NSI_Premiere.db',uid:1,travail:false,questions:30}];
 const q=(i)=>({id:i,domaine_id:2,niveau:2,type_question:'multiple',enonce:en[1],explication:'',active:true,images:[],reponses:['Il affiche trois lignes','Il commence à zéro','Il ne finit jamais'].map((t,k)=>({id:k,texte:t,correcte:k<2,images:[]}))});
 const rep={systeme:()=>'android',reglages_poste:()=>({affichage:aff}),bases_ouvertes:()=>bases,domaines:()=>dom,resumes:()=>R,question:a=>q(a.id),enregistrer_reglages_poste:()=>null,
 bilan:()=>[1,2,3].map(n=>({domaine_id:1,domaine:dom[0].nom,niveau:n,nombre:10})),disponibles:()=>30,en_tete_pdf:()=>({organisme:'Centre de formation',titre:'Réseaux',consignes:'',logo:null}),
 tirer_pdf:()=>R.slice(0,8).map(r=>({...r})),info_export:()=>({titre:'',prochaine_version:2,mot_de_passe_min:8}),exports:()=>[{version:1,type_paquet:'examen',cree_le:'2026-12-29 07:00',nb_questions:60,empreinte:'a'.repeat(64)}],
 nouveau_fichier:a=>'/x/'+a.nom,generer_pdf:()=>({sujet:'/x/s.pdf',corrige:'/x/s-corrige.pdf',questions:8}),publier_fichiers:()=>({emplacement:'Documents/QCM Concepteur/Sujets PDF/reseaux.pdf',adresses:['a','b']}),
 bases_appareil:()=>[{nom:'Linux.db',chemin:'/x/Linux.db',ouverte:true},{nom:'SQL.db',chemin:'/x/SQL.db',ouverte:true},{nom:'Une base au nom vraiment très long pour un téléphone.db',chemin:'/x/U.db',ouverte:true}],
 demarrer_test:()=>({reglages:{mode:'fin',duree_minutes:null,afficher_corrige:true},questions:[q(1),q(2)].map(x=>({...x,propositions:x.reponses}))}),"plugin:app|register_listener":()=>null,"plugin:app|version":()=>'0.7.0'};
 window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(c,a)=>{if(!rep[c]){console.log('INCONNU',c);return null}return rep[c](a)}};