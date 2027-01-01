import {defineConfig} from 'vite'
import {svelte} from '@sveltejs/vite-plugin-svelte'
import {cpSync} from 'node:fs'
export default defineConfig({
  plugins:[svelte(),{name:'pdf-resources',writeBundle(){
    for (const folder of ['cmaps','standard_fonts','wasm']) cpSync('node_modules/pdfjs-dist/'+folder,'dist/'+folder,{recursive:true})
  }}],
  build:{target:'chrome115',chunkSizeWarningLimit:900}
})
