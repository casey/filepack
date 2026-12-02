import { json } from './page.js';

let form = document.querySelector('form');

if (!window.PublicKeyCredential?.parseRequestOptionsFromJSON) {
  form.querySelector('fieldset').disabled = true;
  form.querySelector('p').hidden = false;
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let options = json();

  let credential = await navigator.credentials.get({
    publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(options),
  });

  form.elements.credential.value = JSON.stringify(credential.toJSON());
  form.submit();
});
