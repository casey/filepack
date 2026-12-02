import { json } from './page.js';

let form = document.querySelector('form');

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let options = json();

  let credential = await navigator.credentials.get({
    publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(options),
  });

  form.elements.credential.value = JSON.stringify(credential.toJSON());
  form.submit();
});
