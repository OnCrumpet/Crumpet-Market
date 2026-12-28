// The words of Crumpet Market's sign-in page in its twelve languages, and the little that
// joins the page to seal.js: read what came after "#", show the two steps, and on
// "Send" seal the code and go on to the TV. Opened without anything after "#", it asks for
// the code the TV shows beside the picture to scan.

'use strict';

// In order: the title, the opening line, step one, its button, what the store shows
// afterwards, step two, what the box is for, the button, "that is not the address",
// "this page was not opened from your TV", and what happens to what is pasted. Those are
// GOG's: {S} is the store's name, {C} what its address has in it. Then what differs: Epic's
// ending, step two, box and mistake; Amazon's ending and box; and for a code that is typed:
// the title, what to do, the box, its button, "that is not the code", and the opening line.
const WORDS = {
 "en": [
  "Sign in to {S} for your TV",
  "Crumpet Market on your TV asked for this. Go on only if you scanned this code from your own TV's screen just now. Two steps:",
  "1. Sign in to {S}",
  "Open {S}'s sign-in",
  "When you have signed in, {S} shows an empty page. Copy that page's address, come back here and paste it below.",
  "2. Paste the address",
  "Paste the address of {S}'s empty page",
  "Send to the TV",
  "That is not the address {S}'s sign-in ends at. It has “{C}” in it.",
  "This page was not opened from the code on your TV, or the code is from too long ago. Scan it again.",
  "Nothing you paste is sent to this page's server. It is sealed in your browser with a key that was shown only in the code on your TV's screen, then handed to your TV on your home network.",
  "When you have signed in, Epic shows a page with a few lines of text. Copy all of it, come back here and paste it below.",
  "2. Paste the text",
  "Paste the text of Epic's page",
  "That is not the text Epic's sign-in ends with. It has “authorizationCode” in it.",
  "When you have signed in, Amazon shows its front page. Copy that page's address, come back here and paste it below.",
  "Paste the address of Amazon's page",
  "Sign in for your TV",
  "Enter the code shown on your TV, next to the picture to scan.",
  "The code on your TV",
  "Go on",
  "That is not the code. It is 16 letters and numbers: compare each one with your TV.",
  "Crumpet Market on your TV asked for this. Go on only if you typed the code from your own TV's screen just now. Two steps:"
 ],
 "es": [
  "Inicia sesión en {S} para tu televisor",
  "Crumpet Market, en tu televisor, lo ha pedido. Continúa solo si acabas de escanear este código en la pantalla de tu propio televisor. Dos pasos:",
  "1. Inicia sesión en {S}",
  "Abrir el inicio de sesión de {S}",
  "Cuando hayas iniciado sesión, {S} muestra una página vacía. Copia la dirección de esa página, vuelve aquí y pégala abajo.",
  "2. Pega la dirección",
  "Pega la dirección de la página vacía de {S}",
  "Enviar al televisor",
  "Esa no es la dirección en la que termina el inicio de sesión de {S}. Contiene «{C}».",
  "Esta página no se abrió desde el código de tu televisor, o el código es de hace demasiado tiempo. Escanéalo de nuevo.",
  "Nada de lo que pegues se envía al servidor de esta página. Se sella en tu navegador con una clave que solo se mostró en el código de la pantalla de tu televisor y luego se entrega a tu televisor en tu red doméstica.",
  "Cuando hayas iniciado sesión, Epic muestra una página con unas líneas de texto. Cópialo todo, vuelve aquí y pégalo abajo.",
  "2. Pega el texto",
  "Pega el texto de la página de Epic",
  "Ese no es el texto con el que termina el inicio de sesión de Epic. Contiene «authorizationCode».",
  "Cuando hayas iniciado sesión, Amazon muestra su página principal. Copia la dirección de esa página, vuelve aquí y pégala abajo.",
  "Pega la dirección de la página de Amazon",
  "Inicia sesión para tu televisor",
  "Escribe el código que muestra tu televisor, junto a la imagen para escanear.",
  "El código de tu televisor",
  "Continuar",
  "Ese no es el código. Son 16 letras y números: compáralos uno a uno con tu televisor.",
  "Crumpet Market, en tu televisor, lo ha pedido. Continúa solo si acabas de escribir el código de la pantalla de tu propio televisor. Dos pasos:"
 ],
 "fr": [
  "Connectez-vous à {S} pour votre téléviseur",
  "Crumpet Market, sur votre téléviseur, l'a demandé. Ne continuez que si vous venez de scanner ce code sur l'écran de votre propre téléviseur. Deux étapes :",
  "1. Connectez-vous à {S}",
  "Ouvrir la connexion à {S}",
  "Une fois connecté, {S} affiche une page vide. Copiez l'adresse de cette page, revenez ici et collez-la ci-dessous.",
  "2. Collez l'adresse",
  "Collez l'adresse de la page vide de {S}",
  "Envoyer au téléviseur",
  "Ce n'est pas l'adresse sur laquelle se termine la connexion à {S}. Elle contient « {C} ».",
  "Cette page n'a pas été ouverte depuis le code de votre téléviseur, ou le code est trop ancien. Scannez-le à nouveau.",
  "Rien de ce que vous collez n'est envoyé au serveur de cette page. C'est scellé dans votre navigateur avec une clé qui n'a été montrée que dans le code affiché sur votre téléviseur, puis remis à votre téléviseur sur votre réseau domestique.",
  "Une fois connecté, Epic affiche une page avec quelques lignes de texte. Copiez tout, revenez ici et collez-le ci-dessous.",
  "2. Collez le texte",
  "Collez le texte de la page d'Epic",
  "Ce n'est pas le texte sur lequel se termine la connexion à Epic. Il contient « authorizationCode ».",
  "Une fois connecté, Amazon affiche sa page d'accueil. Copiez l'adresse de cette page, revenez ici et collez-la ci-dessous.",
  "Collez l'adresse de la page d'Amazon",
  "Connectez-vous pour votre téléviseur",
  "Saisissez le code affiché sur votre téléviseur, à côté de l'image à scanner.",
  "Le code de votre téléviseur",
  "Continuer",
  "Ce n'est pas le code. Il compte 16 lettres et chiffres : comparez-les un à un avec votre téléviseur.",
  "Crumpet Market, sur votre téléviseur, l'a demandé. Ne continuez que si vous venez de saisir le code affiché sur l'écran de votre propre téléviseur. Deux étapes :"
 ],
 "de": [
  "Bei {S} für deinen Fernseher anmelden",
  "Crumpet Market auf deinem Fernseher hat darum gebeten. Mach nur weiter, wenn du diesen Code gerade eben vom Bildschirm deines eigenen Fernsehers gescannt hast. Zwei Schritte:",
  "1. Bei {S} anmelden",
  "{S}-Anmeldung öffnen",
  "Nach der Anmeldung zeigt {S} eine leere Seite. Kopiere die Adresse dieser Seite, komm hierher zurück und füge sie unten ein.",
  "2. Adresse einfügen",
  "Adresse der leeren {S}-Seite einfügen",
  "An den Fernseher senden",
  "Das ist nicht die Adresse, bei der die {S}-Anmeldung endet. Sie enthält „{C}“.",
  "Diese Seite wurde nicht über den Code auf deinem Fernseher geöffnet, oder der Code ist zu alt. Scanne ihn erneut.",
  "Nichts, was du einfügst, wird an den Server dieser Seite gesendet. Es wird in deinem Browser mit einem Schlüssel versiegelt, der nur im Code auf dem Bildschirm deines Fernsehers zu sehen war, und dann in deinem Heimnetz an deinen Fernseher übergeben.",
  "Nach der Anmeldung zeigt Epic eine Seite mit ein paar Zeilen Text. Kopiere alles, komm hierher zurück und füge es unten ein.",
  "2. Text einfügen",
  "Text der Epic-Seite einfügen",
  "Das ist nicht der Text, mit dem die Epic-Anmeldung endet. Er enthält „authorizationCode“.",
  "Nach der Anmeldung zeigt Amazon seine Startseite. Kopiere die Adresse dieser Seite, komm hierher zurück und füge sie unten ein.",
  "Adresse der Amazon-Seite einfügen",
  "Für deinen Fernseher anmelden",
  "Gib den Code ein, der auf deinem Fernseher neben dem Bild zum Scannen steht.",
  "Der Code auf deinem Fernseher",
  "Weiter",
  "Das ist nicht der Code. Er hat 16 Buchstaben und Ziffern: Vergleiche jede einzelne mit deinem Fernseher.",
  "Crumpet Market auf deinem Fernseher hat darum gebeten. Mach nur weiter, wenn du den Code gerade eben vom Bildschirm deines eigenen Fernsehers abgetippt hast. Zwei Schritte:"
 ],
 "pt": [
  "Inicie sessão no {S} para a sua TV",
  "O Crumpet Market na sua TV pediu isto. Continue apenas se acabou de ler este código no ecrã da sua própria TV. Dois passos:",
  "1. Inicie sessão no {S}",
  "Abrir o início de sessão do {S}",
  "Depois de iniciar sessão, o {S} mostra uma página vazia. Copie o endereço dessa página, volte aqui e cole-o abaixo.",
  "2. Cole o endereço",
  "Cole o endereço da página vazia do {S}",
  "Enviar para a TV",
  "Esse não é o endereço em que termina o início de sessão do {S}. Contém «{C}».",
  "Esta página não foi aberta a partir do código na sua TV, ou o código é demasiado antigo. Leia-o novamente.",
  "Nada do que colar é enviado para o servidor desta página. É selado no seu navegador com uma chave que só foi mostrada no código no ecrã da sua TV e depois entregue à sua TV na sua rede doméstica.",
  "Depois de iniciar sessão, a Epic mostra uma página com algumas linhas de texto. Copie tudo, volte aqui e cole-o abaixo.",
  "2. Cole o texto",
  "Cole o texto da página da Epic",
  "Esse não é o texto com que termina o início de sessão da Epic. Contém «authorizationCode».",
  "Depois de iniciar sessão, a Amazon mostra a sua página inicial. Copie o endereço dessa página, volte aqui e cole-o abaixo.",
  "Cole o endereço da página da Amazon",
  "Inicie sessão para a sua TV",
  "Introduza o código mostrado na sua TV, ao lado da imagem para ler.",
  "O código da sua TV",
  "Continuar",
  "Esse não é o código. São 16 letras e números: compare-os um a um com a sua TV.",
  "O Crumpet Market na sua TV pediu isto. Continue apenas se acabou de escrever o código do ecrã da sua própria TV. Dois passos:"
 ],
 "it": [
  "Accedi a {S} per la tua TV",
  "Lo ha chiesto Crumpet Market sulla tua TV. Continua solo se hai appena scansionato questo codice dallo schermo della tua TV. Due passaggi:",
  "1. Accedi a {S}",
  "Apri l'accesso a {S}",
  "Dopo l'accesso, {S} mostra una pagina vuota. Copia l'indirizzo di quella pagina, torna qui e incollalo sotto.",
  "2. Incolla l'indirizzo",
  "Incolla l'indirizzo della pagina vuota di {S}",
  "Invia alla TV",
  "Non è l'indirizzo a cui termina l'accesso a {S}. Contiene «{C}».",
  "Questa pagina non è stata aperta dal codice sulla tua TV, oppure il codice è troppo vecchio. Scansionalo di nuovo.",
  "Niente di ciò che incolli viene inviato al server di questa pagina. Viene sigillato nel tuo browser con una chiave mostrata solo nel codice sullo schermo della tua TV e poi consegnato alla tua TV sulla rete di casa.",
  "Dopo l'accesso, Epic mostra una pagina con alcune righe di testo. Copiale tutte, torna qui e incollale sotto.",
  "2. Incolla il testo",
  "Incolla il testo della pagina di Epic",
  "Non è il testo con cui termina l'accesso a Epic. Contiene «authorizationCode».",
  "Dopo l'accesso, Amazon mostra la sua pagina iniziale. Copia l'indirizzo di quella pagina, torna qui e incollalo sotto.",
  "Incolla l'indirizzo della pagina di Amazon",
  "Accedi per la tua TV",
  "Inserisci il codice mostrato sulla tua TV, accanto all'immagine da scansionare.",
  "Il codice sulla tua TV",
  "Continua",
  "Non è il codice. Sono 16 lettere e numeri: confrontali uno per uno con la tua TV.",
  "Lo ha chiesto Crumpet Market sulla tua TV. Continua solo se hai appena digitato il codice dallo schermo della tua TV. Due passaggi:"
 ],
 "ru": [
  "Вход в {S} для вашего телевизора",
  "Об этом попросил Crumpet Market на вашем телевизоре. Продолжайте, только если вы только что отсканировали этот код с экрана своего телевизора. Два шага:",
  "1. Войдите в {S}",
  "Открыть вход в {S}",
  "После входа {S} покажет пустую страницу. Скопируйте адрес этой страницы, вернитесь сюда и вставьте его ниже.",
  "2. Вставьте адрес",
  "Вставьте адрес пустой страницы {S}",
  "Отправить на телевизор",
  "Это не тот адрес, на котором заканчивается вход в {S}. В нём есть «{C}».",
  "Эта страница открыта не по коду с вашего телевизора, или код слишком старый. Отсканируйте его снова.",
  "Ничего из вставленного не отправляется на сервер этой страницы. Оно запечатывается в вашем браузере ключом, который был показан только в коде на экране вашего телевизора, и передаётся телевизору в домашней сети.",
  "После входа Epic покажет страницу с несколькими строками текста. Скопируйте его целиком, вернитесь сюда и вставьте ниже.",
  "2. Вставьте текст",
  "Вставьте текст страницы Epic",
  "Это не тот текст, которым заканчивается вход в Epic. В нём есть «authorizationCode».",
  "После входа Amazon покажет свою главную страницу. Скопируйте адрес этой страницы, вернитесь сюда и вставьте его ниже.",
  "Вставьте адрес страницы Amazon",
  "Вход для вашего телевизора",
  "Введите код, показанный на телевизоре рядом с картинкой для сканирования.",
  "Код на вашем телевизоре",
  "Продолжить",
  "Это не тот код. В нём 16 букв и цифр: сверьте каждую с телевизором.",
  "Об этом попросил Crumpet Market на вашем телевизоре. Продолжайте, только если вы только что ввели код с экрана своего телевизора. Два шага:"
 ],
 "zh": [
  "为你的电视登录 {S}",
  "你电视上的 Crumpet Market 请求进行此操作。只有在你刚刚从自己电视的屏幕上扫描了这个二维码时才继续。分两步：",
  "1. 登录 {S}",
  "打开 {S} 登录页面",
  "登录后，{S} 会显示一个空白页面。复制该页面的地址，回到这里并粘贴在下面。",
  "2. 粘贴地址",
  "粘贴 {S} 空白页面的地址",
  "发送到电视",
  "这不是 {S} 登录结束时的地址。那个地址里有“{C}”。",
  "此页面不是通过你电视上的二维码打开的，或者二维码已过期。请重新扫描。",
  "你粘贴的内容不会发送到此页面的服务器。它会在你的浏览器中用仅在你电视屏幕上的二维码里出现过的密钥加密，然后在家庭网络中交给你的电视。",
  "登录后，Epic 会显示一个只有几行文字的页面。复制全部文字，回到这里并粘贴在下面。",
  "2. 粘贴文字",
  "粘贴 Epic 页面上的文字",
  "这不是 Epic 登录结束时的文字。那段文字里有“authorizationCode”。",
  "登录后，Amazon 会显示它的首页。复制该页面的地址，回到这里并粘贴在下面。",
  "粘贴 Amazon 页面的地址",
  "为你的电视登录",
  "输入电视上二维码旁边显示的代码。",
  "电视上的代码",
  "继续",
  "代码不对。代码由 16 个字母和数字组成：请与电视逐一核对。",
  "你电视上的 Crumpet Market 请求进行此操作。只有在你刚刚输入了自己电视屏幕上的代码时才继续。分两步："
 ],
 "ja": [
  "テレビ用に {S} にサインイン",
  "テレビの Crumpet Market からの依頼です。ご自分のテレビの画面からこのコードを今読み取った場合にのみ進めてください。手順は 2 つです。",
  "1. {S} にサインイン",
  "{S} のサインインを開く",
  "サインインすると、{S} は空白のページを表示します。そのページのアドレスをコピーし、ここに戻って下に貼り付けてください。",
  "2. アドレスを貼り付け",
  "{S} の空白ページのアドレスを貼り付け",
  "テレビに送信",
  "それは {S} のサインインが終わるアドレスではありません。「{C}」が含まれているはずです。",
  "このページはテレビのコードから開かれていないか、コードが古すぎます。もう一度読み取ってください。",
  "貼り付けた内容がこのページのサーバーに送られることはありません。テレビの画面のコードにだけ表示された鍵でブラウザー内で封をし、家庭内ネットワークでテレビに渡します。",
  "サインインすると、Epic は数行の文字だけのページを表示します。すべてコピーし、ここに戻って下に貼り付けてください。",
  "2. 文字を貼り付け",
  "Epic のページの文字を貼り付け",
  "それは Epic のサインインの最後に表示される文字ではありません。「authorizationCode」が含まれているはずです。",
  "サインインすると、Amazon はトップページを表示します。そのページのアドレスをコピーし、ここに戻って下に貼り付けてください。",
  "Amazon のページのアドレスを貼り付け",
  "テレビ用にサインイン",
  "テレビの読み取り用の画像の横に表示されているコードを入力してください。",
  "テレビのコード",
  "続ける",
  "コードが違います。16 文字の英数字です。テレビと 1 文字ずつ見比べてください。",
  "テレビの Crumpet Market からの依頼です。ご自分のテレビの画面のコードを今入力した場合にのみ進めてください。手順は 2 つです。"
 ],
 "ko": [
  "TV용 {S} 로그인",
  "TV의 Crumpet Market가 요청했습니다. 방금 본인 TV 화면에서 이 코드를 스캔한 경우에만 계속하세요. 두 단계입니다.",
  "1. {S}에 로그인",
  "{S} 로그인 열기",
  "로그인하면 {S}이(가) 빈 페이지를 보여 줍니다. 그 페이지의 주소를 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "2. 주소 붙여넣기",
  "{S} 빈 페이지의 주소 붙여넣기",
  "TV로 보내기",
  "{S} 로그인이 끝나는 주소가 아닙니다. 그 주소에는 “{C}”가 들어 있습니다.",
  "이 페이지가 TV의 코드로 열리지 않았거나 코드가 너무 오래되었습니다. 다시 스캔하세요.",
  "붙여 넣은 내용은 이 페이지의 서버로 보내지 않습니다. TV 화면의 코드에만 표시된 키로 브라우저에서 봉인한 뒤 가정 내 네트워크에서 TV에 전달합니다.",
  "로그인하면 Epic이 몇 줄의 텍스트가 있는 페이지를 보여 줍니다. 모두 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "2. 텍스트 붙여넣기",
  "Epic 페이지의 텍스트 붙여넣기",
  "Epic 로그인이 끝날 때 나오는 텍스트가 아닙니다. 그 텍스트에는 “authorizationCode”가 들어 있습니다.",
  "로그인하면 Amazon이 첫 페이지를 보여 줍니다. 그 페이지의 주소를 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "Amazon 페이지의 주소 붙여넣기",
  "TV용 로그인",
  "TV의 스캔용 그림 옆에 표시된 코드를 입력하세요.",
  "TV의 코드",
  "계속",
  "코드가 아닙니다. 16자리 영문자와 숫자입니다. TV와 하나씩 비교해 보세요.",
  "TV의 Crumpet Market가 요청했습니다. 방금 본인 TV 화면의 코드를 입력한 경우에만 계속하세요. 두 단계입니다."
 ],
 "hi": [
  "अपने टीवी के लिए {S} में साइन इन करें",
  "आपके टीवी के Crumpet Market ने यह माँगा है। तभी आगे बढ़ें जब आपने यह कोड अभी-अभी अपने ही टीवी की स्क्रीन से स्कैन किया हो। दो चरण:",
  "1. {S} में साइन इन करें",
  "{S} का साइन-इन खोलें",
  "साइन इन करने के बाद {S} एक खाली पेज दिखाता है। उस पेज का पता कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "2. पता पेस्ट करें",
  "{S} के खाली पेज का पता पेस्ट करें",
  "टीवी को भेजें",
  "यह वह पता नहीं है जिस पर {S} का साइन-इन खत्म होता है। उसमें “{C}” होता है।",
  "यह पेज आपके टीवी के कोड से नहीं खोला गया, या कोड बहुत पुराना है। उसे फिर से स्कैन करें।",
  "आप जो पेस्ट करते हैं वह इस पेज के सर्वर को नहीं भेजा जाता। उसे आपके ब्राउज़र में उस कुंजी से सील किया जाता है जो केवल आपके टीवी की स्क्रीन के कोड में दिखाई गई थी, फिर आपके घर के नेटवर्क पर आपके टीवी को दिया जाता है।",
  "साइन इन करने के बाद Epic कुछ पंक्तियों के टेक्स्ट वाला एक पेज दिखाता है। पूरा टेक्स्ट कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "2. टेक्स्ट पेस्ट करें",
  "Epic के पेज का टेक्स्ट पेस्ट करें",
  "यह वह टेक्स्ट नहीं है जिस पर Epic का साइन-इन खत्म होता है। उसमें “authorizationCode” होता है।",
  "साइन इन करने के बाद Amazon अपना मुख्य पेज दिखाता है। उस पेज का पता कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "Amazon के पेज का पता पेस्ट करें",
  "अपने टीवी के लिए साइन इन करें",
  "अपने टीवी पर स्कैन करने वाली तस्वीर के पास दिखाया गया कोड डालें।",
  "आपके टीवी का कोड",
  "आगे बढ़ें",
  "यह वह कोड नहीं है। उसमें 16 अक्षर और अंक होते हैं: हर एक को अपने टीवी से मिलाएँ।",
  "आपके टीवी के Crumpet Market ने यह माँगा है। तभी आगे बढ़ें जब आपने अभी-अभी अपने ही टीवी की स्क्रीन का कोड टाइप किया हो। दो चरण:"
 ],
 "ar": [
  "سجّل الدخول إلى {S} لتلفازك",
  "طلب ذلك Crumpet Market على تلفازك. تابع فقط إذا كنت قد مسحت هذا الرمز للتو من شاشة تلفازك أنت. خطوتان:",
  "1. سجّل الدخول إلى {S}",
  "فتح تسجيل الدخول إلى {S}",
  "بعد تسجيل الدخول يعرض {S} صفحة فارغة. انسخ عنوان تلك الصفحة، ثم عد إلى هنا والصقه أدناه.",
  "2. الصق العنوان",
  "الصق عنوان صفحة {S} الفارغة",
  "إرسال إلى التلفاز",
  "هذا ليس العنوان الذي ينتهي عنده تسجيل الدخول إلى {S}. يحتوي ذلك العنوان على «{C}».",
  "لم تُفتح هذه الصفحة من الرمز على تلفازك، أو أن الرمز قديم جدًا. امسحه من جديد.",
  "لا يُرسل شيء مما تلصقه إلى خادم هذه الصفحة. يُختم في متصفحك بمفتاح لم يظهر إلا في الرمز على شاشة تلفازك، ثم يُسلَّم إلى تلفازك على شبكتك المنزلية.",
  "بعد تسجيل الدخول يعرض Epic صفحة فيها بضعة أسطر من النص. انسخها كلها، ثم عد إلى هنا والصقها أدناه.",
  "2. الصق النص",
  "الصق نص صفحة Epic",
  "هذا ليس النص الذي ينتهي به تسجيل الدخول إلى Epic. يحتوي ذلك النص على «authorizationCode».",
  "بعد تسجيل الدخول يعرض Amazon صفحته الرئيسية. انسخ عنوان تلك الصفحة، ثم عد إلى هنا والصقه أدناه.",
  "الصق عنوان صفحة Amazon",
  "سجّل الدخول لتلفازك",
  "أدخل الرمز الظاهر على تلفازك بجانب الصورة المخصصة للمسح.",
  "الرمز على تلفازك",
  "متابعة",
  "هذا ليس الرمز. يتكون من 16 حرفًا ورقمًا: قارن كل واحد منها بتلفازك.",
  "طلب ذلك Crumpet Market على تلفازك. تابع فقط إذا كنت قد كتبت الرمز للتو من شاشة تلفازك أنت. خطوتان:"
 ]
};

(function () {
  // Inside another site's page this one does nothing: whoever framed it could lay
  // their own page over it and have the person paste a sign-in into theirs.
  const framed = (function () {
    try {
      return window.top !== window.self;
    } catch (e) {
      return true;
    }
  })();
  const browsers = String((typeof navigator !== 'undefined' && navigator.language) || 'en').slice(0, 2);
  const put = (id, text) => (document.getElementById(id).textContent = text);
  const show = (id, shown) => (document.getElementById(id).hidden = !shown);

  // The words for one sign-in (or none yet), in the person's language.
  function words(want) {
    const language = (want && WORDS[want.language] && want.language) || (WORDS[browsers] ? browsers : 'en');
    document.documentElement.lang = language;
    document.documentElement.dir = language === 'ar' ? 'rtl' : 'ltr';
    const all = WORDS[language].slice();
    if (!want) return all;
    if (want.what === 'epic') [all[4], all[5], all[6], all[8]] = all.slice(11, 15);
    if (want.what === 'amazon') [all[4], all[6]] = all.slice(15, 17);
    const { name, has } = STORES[want.what];
    return all.map((text) => text.replaceAll('{S}', name).replaceAll('{C}', has));
  }

  // The two steps: sign in at the store, and send what it ends with to the TV.
  async function steps(want, typed) {
    const said = words(want);
    document.getElementById('open').href = await opens(want);
    put('title', said[0]);
    put('note', said[10]);
    put('wrong', '');
    put('intro', typed ? said[22] : said[1]);
    put('one', said[2]);
    put('open', said[3]);
    put('after', said[4]);
    put('two', said[5]);
    put('send', said[7]);
    // Where the sealed code will go, shown so that it can be held against the TV: the
    // address alone, which needs no words.
    put('where', '\u2192 ' + want.to.replace(/\/[0-9a-f]{32}$/, ''));
    const pasted = document.getElementById('pasted');
    pasted.placeholder = said[6];
    pasted.setAttribute('aria-label', said[6]);
    show('ask', false);
    show('steps', true);
    document.getElementById('send').addEventListener('click', async () => {
      const code = codeIn(pasted.value, want.what);
      if (!code) {
        put('wrong', said[8]);
        return;
      }
      put('wrong', '');
      // Sealed here, in this browser; then on to the TV, which alone can open it.
      location.href = onward(want.to, await seal(want.key, code));
    });
  }

  // No picture was scanned: ask for the code beside it.
  function ask() {
    const said = words(null);
    put('title', said[17]);
    put('type', said[18]);
    put('go', said[20]);
    const typed = document.getElementById('typed');
    typed.setAttribute('aria-label', said[19]);
    show('ask', true);
    document.getElementById('ask').addEventListener('submit', async (event) => {
      event.preventDefault();
      const want = await askedFor(typed.value);
      if (!want) {
        put('wrong', said[21]);
        return;
      }
      // Steam's own app does the rest, at the address the TV sends the browser on to.
      if (want.what === 'steam') location.href = 'http://' + want.to;
      else await steps(want, true);
    });
  }

  if (framed) {
    const said = words(null);
    put('title', said[17]);
    put('wrong', said[9]);
    return;
  }
  const want = asked(location.hash);
  if (want) steps(want, false);
  else {
    if (location.hash.length > 1) put('wrong', words(null)[9]);
    ask();
  }
})();
