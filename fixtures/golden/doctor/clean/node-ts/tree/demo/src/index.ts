import 'dotenv/config';

const name = process.env.APP_NAME ?? 'world';
console.log(`Hello, ${name}!`);
