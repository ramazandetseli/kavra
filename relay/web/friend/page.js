// The page behind an invitation. The secret stands behind the # of the address: the browser keeps that part to itself, and this page only copies it.
const turkish = (navigator.language || "en").toLowerCase().startsWith("tr"), L = (english, local) => turkish ? local : english, $ = id => document.getElementById(id)
const good = /^#[A-Za-z0-9_-]{43}$/.test(location.hash)
document.documentElement.lang = turkish ? "tr" : "en"
document.title = L("Kavra: a friend invites you", "Kavra: bir arkadaşın seni çağırıyor")
$("title").textContent = L("A friend invites you to their Kavra city", "Bir arkadaşın seni Kavra'daki şehrine çağırıyor")
$("what").textContent = L("In Kavra every project is a house that grows with your work. Friends can visit each other's cities.", "Kavra'da her proje bir ev, çalıştıkça büyüyor. Arkadaşlar birbirinin şehrini gezebiliyor.")
$("copy").textContent = good ? L("Copy the link", "Linki kopyala") : L("This link is not complete", "Bu link eksik"); $("copy").disabled = !good
$("copy").onclick = async () => { try { await navigator.clipboard.writeText(location.href); $("copy").textContent = L("Copied", "Kopyalandı") } catch { $("copy").textContent = L("Copy it from the address bar", "Adres çubuğundan kopyala") } }
for (const words of [L("Open Kavra on your computer, then My city, then Friends.", "Bilgisayarında Kavra'yı aç, Şehrim'e gir, Arkadaşlar'a bas."), L("Paste the link there and press Add.", "Linki oraya yapıştır, Ekle'ye bas."), L("Both screens show four signs. If they are the same, both of you say yes.", "İkinizin ekranında dört işaret çıkar. Aynıysa ikiniz de evet dersiniz.")]) { const one = document.createElement("li"); one.textContent = words; $("steps").append(one) }
$("safe").textContent = L("The link works for one person and for one day. Your friend never sees your code, chats, file names or folders.", "Link tek kişilik ve bir gün geçerli. Arkadaşın kodunu, sohbetlerini, dosya adlarını ve klasörlerini asla göremez.")
$("get").textContent = L("You don't have Kavra yet? It is free, for Mac and Windows.", "Kavra yok mu? Mac ve Windows için ücretsiz.")
