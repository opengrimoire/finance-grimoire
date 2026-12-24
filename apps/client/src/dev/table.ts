import { mount } from "svelte";
import Table from "./Table.svelte";
import "../app.css";

const target = document.getElementById("app");
if (!target) throw new Error("table.html has no #app element");

// The address chooses the theme, for example `table.html?dark`.
document.documentElement.dataset["theme"] = location.search === "?dark" ? "dark" : "light";
mount(Table, { target });
