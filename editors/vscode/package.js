'use strict';
const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process'),os=require('node:os');
const root=__dirname, temp=fs.mkdtempSync(path.join(os.tmpdir(),'circuit-vsix-'));
try {
  fs.mkdirSync(path.join(temp,'extension'));
  for(const f of ['package.json','extension.js','core.js','buffers.js','README.md'])fs.copyFileSync(path.join(root,f),path.join(temp,'extension',f));
  fs.writeFileSync(path.join(temp,'extension.vsixmanifest'),`<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011"><Metadata><Identity Language="en-US" Id="circuitpr" Version="0.1.0" Publisher="circuitpr"/><DisplayName>CircuitPR</DisplayName><Description xml:space="preserve">Navigate Rust and CircuitPR diagrams</Description></Metadata><Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation><Dependencies/><Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/><Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/></Assets></PackageManifest>`);
  fs.writeFileSync(path.join(temp,'[Content_Types].xml'),`<?xml version="1.0" encoding="utf-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="json" ContentType="application/json"/><Default Extension="js" ContentType="application/javascript"/><Default Extension="md" ContentType="text/markdown"/><Default Extension="vsixmanifest" ContentType="text/xml"/></Types>`);
  const out=path.join(root,'circuitpr-0.1.0.vsix');
  if(fs.existsSync(out))fs.unlinkSync(out);
  cp.execFileSync('zip',['-q','-r',out,'extension','extension.vsixmanifest','[Content_Types].xml'],{cwd:temp,stdio:'inherit'});
  console.log(out);
} finally {fs.rmSync(temp,{recursive:true,force:true});}
