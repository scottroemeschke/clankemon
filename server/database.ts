// Says which database the server has, because `cf d1` wants its number and not its name.
import config from './cloudflare.config.ts'

console.log(config.worker.env.DB.id)
