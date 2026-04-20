import { foo } from "./other";
import React from "react";

export function greet(name: string): string {
  return `hello ${name}`;
}

export class Dog {
  bark() {}
}

export interface Animal {
  name: string;
}

export type ID = string | number;

export enum Color { Red, Green }

export const VERSION = "1.0";
