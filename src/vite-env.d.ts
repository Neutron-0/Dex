/// <reference types="vite/client" />

declare module "*.css" {}
declare module "*.svg" {
  const content: React.FC<React.SVGProps<SVGSVGElement>>;
  export default content;
}
