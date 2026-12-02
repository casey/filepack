import { json } from './page.js';

let form = document.querySelector('form');

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let options = json();
  options.user.name = form.elements.username.value;
  options.user.displayName = form.elements.username.value;

  let credential = await navigator.credentials.create({
    publicKey: PublicKeyCredential.parseCreationOptionsFromJSON(options),
  });

  form.elements.credential.value = JSON.stringify(credential.toJSON());
  form.submit();
});
