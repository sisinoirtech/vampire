# De C# a Vampire

Las librerías oficiales de C#, por orden de importancia, y cómo se hace lo mismo en Vampire. La lista sale del [código de .NET](https://github.com/dotnet/runtime/tree/main/src/libraries); el orden es una opinión, según cuánto se usan en programas y juegos.

No son copias. Cada una se pensó de nuevo para Vampire: hace lo que se usa casi siempre, con pocos nombres. Las que hoy no tienen equivalente dicen por qué.

`vampire libs` muestra las bibliotecas incluidas, y `vampire map lib/golem.vamp`, desde el repositorio, todo lo que trae una.

## Listas

| | En C# | En Vampire |
|---|---|---|
| 1 | `System.Runtime`, `System.Private.CoreLib`: textos, números, `Math` | El lenguaje, y [`alquimia`](../lib/alquimia.vamp) |
| 2 | `System.Collections`, `System.Collections.NonGeneric`, `System.Collections.Specialized` | `list` y `dict` del lenguaje, [`aquelarre`](../lib/aquelarre.vamp), [`cortejo`](../lib/cortejo.vamp) y [`linaje`](../lib/linaje.vamp) |
| 3 | `System.Linq` | Funciones de las listas: `.map` `.filter` `.group_by` `.sorted_by`... |
| 4 | `System.Console` | `print` e `input` |
| 5 | `System.IO.FileSystem.DriveInfo` y el resto de `System.IO` | `files`, [`sendero`](../lib/sendero.vamp) y [`mausoleo`](../lib/mausoleo.vamp). Falta el espacio libre del disco |
| 6 | `System.Text.Json`, `System.Runtime.Serialization.Json` | [`pergamino`](../lib/pergamino.vamp) |
| 7 | `System.Net.Http`, `System.Net.Http.Json`, `System.Net.Requests`, `System.Net.WebClient`, `System.Net.Http.WinHttpHandler`, `System.Net.WebHeaderCollection` | [`cuervo`](../lib/cuervo.vamp) |
| 8 | `System.Text.RegularExpressions` | [`olfato`](../lib/olfato.vamp) |
| 9 | `DateTime`, `TimeSpan` y `Stopwatch`; `Microsoft.Bcl.TimeProvider` | [`eternidad`](../lib/eternidad.vamp) |
| 10 | `System.Numerics.Vectors`, `Microsoft.Bcl.Numerics` | [`vuelo`](../lib/vuelo.vamp) y [`espejo`](../lib/espejo.vamp) |
| 11 | `Random` | [`destino`](../lib/destino.vamp) |
| 12 | `decimal` | [`tesoro`](../lib/tesoro.vamp) |
| 13 | `System.Security.Cryptography`, `System.Security.Cryptography.Cng`, `System.Security.Cryptography.Csp`, `System.Security.Cryptography.OpenSsl`, `Microsoft.Bcl.Cryptography` | [`sangre`](../lib/sangre.vamp) y [`sombra`](../lib/sombra.vamp). Falta cifrar |
| 14 | `System.IO.Compression`, `System.IO.Compression.ZipFile` | [`ataud`](../lib/ataud.vamp) |
| 15 | `System.Diagnostics.Process` | [`esbirro`](../lib/esbirro.vamp) |
| 16 | `Microsoft.Extensions.Logging` y sus partes: `.Abstractions`, `.Configuration`, `.Console`, `.Debug`, `.EventLog`, `.EventSource`, `.TraceSource` | [`cronica`](../lib/cronica.vamp) |
| 17 | `Microsoft.Extensions.Configuration` y sus partes: `.Abstractions`, `.Binder`, `.FileExtensions`, `.Ini`, `.Json`, `.UserSecrets`, `.Xml`; `System.Configuration.ConfigurationManager` | [`ritual`](../lib/ritual.vamp) y [`pergamino`](../lib/pergamino.vamp) |
| 18 | `Microsoft.Extensions.Configuration.CommandLine` | [`conjuro`](../lib/conjuro.vamp) |
| 19 | `System.Private.Xml`, `System.Private.Xml.Linq`, `System.Xml.ReaderWriter`, `System.Xml.XDocument`, `System.Xml.XmlSerializer`, `System.Runtime.Serialization.Xml` | [`dinastia`](../lib/dinastia.vamp) |
| 20 | `System.Private.Uri`, `System.Web.HttpUtility`, `System.Text.Encodings.Web`, `System.Text.Encoding.Extensions` | [`disfraz`](../lib/disfraz.vamp) |
| 21 | Formatos de números y `System.Globalization` | [`gala`](../lib/gala.vamp). Los nombres de meses y días están en español |
| 22 | `System.Runtime.Numerics` | [`leviatan`](../lib/leviatan.vamp) y [`quimera`](../lib/quimera.vamp) |
| 23 | `System.Runtime.Caching`, `Microsoft.Extensions.Caching.Abstractions`, `Microsoft.Extensions.Caching.Memory` | [`guarida`](../lib/guarida.vamp) |
| 24 | `Microsoft.Extensions.FileSystemGlobbing`, `Microsoft.Extensions.FileProviders.Abstractions`, `Microsoft.Extensions.FileProviders.Composite`, `Microsoft.Extensions.FileProviders.Physical` | `sendero.matches` y `mausoleo.find` |
| 25 | `System.IO.Hashing` | `sangre.crc32` |
| 26 | `System.Drawing.Primitives` | `castillo.Color` y `vuelo.Vec2` |
| 27 | `System.Runtime.InteropServices` | `extern` y `unsafe` |
| 28 | `System.Collections.Immutable` | `let`: lo que se crea así no cambia |
| 29 | `System.Memory`, `System.Memory.Data`, `Microsoft.Bcl.Memory` | `.slice` y `.bytes()` |
| 30 | `Microsoft.Extensions.Options`, `Microsoft.Extensions.Options.ConfigurationExtensions`, `Microsoft.Extensions.Primitives` | Un `struct` con valores iniciales |
| 31 | `System.ObjectModel`, `System.ComponentModel`, `System.ComponentModel.Primitives`, `System.ComponentModel.TypeConverter` | `struct` y funciones guardadas como valor |
| 32 | `System.Diagnostics.Contracts`, `System.Diagnostics.StackTrace` | `assert` y `panic`, que dicen el archivo y la línea |
| 33 | `System.Threading`, `System.Threading.Thread`, `System.Threading.ThreadPool`, `System.Threading.Tasks.Parallel`, `System.Linq.Parallel`, `System.Collections.Concurrent` | [`legion`](../lib/legion.vamp) |
| 34 | `System.Threading.Channels`, `System.Threading.Tasks.Dataflow` | `legion.Channel` |

Para juegos, C# no trae nada: por eso existe Unity. [Aquí](motores.md) está la comparación con los motores. Vampire incluye [`castillo`](../lib/castillo.vamp), [`retrato`](../lib/retrato.vamp), [`aleteo`](../lib/aleteo.vamp), [`aullido`](../lib/aullido.vamp), [`acecho`](../lib/acecho.vamp), [`golem`](../lib/golem.vamp) y [`laberinto`](../lib/laberinto.vamp).

## Faltan

En el orden en que conviene hacerlas.

| | En C# | Qué falta |
|---|---|---|
| 35 | `System.Net.Sockets`, `System.Net.Primitives`, `System.Net.NameResolution`, `System.Net.Ping`, `System.Net.NetworkInformation` | Conexiones directas, para partidas en línea |
| 36 | `System.Net.WebSockets`, `System.Net.WebSockets.Client`, `System.Net.ServerSentEvents`, `System.Net.Quic` | Dependen de las conexiones |
| 37 | `System.Net.HttpListener` | Un servidor: módulo 7, Web |
| 38 | `System.Data.Common`, `System.Data.Odbc`, `System.Data.OleDb`, `System.Transactions.Local` | Bases de datos; la primera será SQLite |
| 39 | `System.Net.Security`, `System.Security.Cryptography.Pkcs`, `System.Security.Cryptography.Cose`, `System.Security.Cryptography.Xml`, `System.Security.Cryptography.ProtectedData` | Cifrar y firmar. Conviene apoyarse en una biblioteca ya revisada por expertos |
| 40 | `System.IO.FileSystem.Watcher` | Avisar cuando cambia un archivo |
| 41 | `System.Net.Mail` | Enviar correos |
| 42 | `System.Formats.Tar`, `System.IO.Compression.Brotli`, `System.Formats.Cbor`, `System.Formats.Asn1` | Otros formatos |
| 43 | `System.Numerics.Tensors`, `System.Runtime.Intrinsics` | Cálculo con muchos números a la vez |
| 44 | `System.Diagnostics.DiagnosticSource`, `System.Diagnostics.Tracing`, `System.Diagnostics.TraceSource`, `System.Diagnostics.TextWriterTraceListener`, `Microsoft.Extensions.Diagnostics`, `Microsoft.Extensions.Diagnostics.Abstractions` | Medir qué parte del programa es lenta |
| 45 | `System.Xml.XPath`, `System.Xml.XPath.XDocument`, `System.ServiceModel.Syndication` | Buscar dentro de un XML, y leer RSS |
| 46 | `System.IO.Ports` | Hablar con aparatos como Arduino |
| 47 | `System.IO.MemoryMappedFiles`, `System.IO.Pipes`, `System.IO.IsolatedStorage` | Compartir datos entre programas |
| 48 | `System.Resources.Extensions`, `System.Resources.Writer` | Guardar dibujos y sonidos dentro del ejecutable |
| 49 | `Microsoft.Extensions.Configuration.EnvironmentVariables` | Leer las variables del sistema |
| 50 | `System.Speech` | Voz |
| 51 | `System.Text.Encoding.CodePages` | Archivos antiguos que no están en UTF-8 |

## No corresponden

Existen por la forma en que está hecho C#, o son de un solo sistema. Vampire no las necesita.

| | En C# | Por qué |
|---|---|---|
| 52 | `System.Reflection.Context`, `System.Reflection.DispatchProxy`, `System.Reflection.Emit`, `System.Reflection.Emit.ILGeneration`, `System.Reflection.Emit.Lightweight`, `System.Reflection.Extensions`, `System.Reflection.Metadata`, `System.Reflection.MetadataLoadContext`, `System.Reflection.Primitives`, `System.Reflection.TypeExtensions`, `System.Linq.Expressions`, `System.Linq.Queryable`, `System.CodeDom`, `Microsoft.CSharp`, `System.Runtime.Loader` | Crean o examinan código mientras el programa corre. Vampire lo decide todo al compilar |
| 53 | `Microsoft.Extensions.DependencyInjection`, `Microsoft.Extensions.DependencyInjection.Abstractions`, `Microsoft.Extensions.DependencyModel`, `Microsoft.Extensions.Hosting`, `Microsoft.Extensions.Hosting.Abstractions`, `Microsoft.Extensions.Hosting.Systemd`, `Microsoft.Extensions.Hosting.WindowsServices`, `Microsoft.Extensions.HostFactoryResolver`, `Microsoft.Extensions.Http`, `Microsoft.Extensions.Options.DataAnnotations`, `System.Composition`, `System.Composition.AttributedModel`, `System.Composition.Convention`, `System.Composition.Hosting`, `System.Composition.Runtime`, `System.Composition.TypedParts`, `System.ComponentModel.Composition`, `System.ComponentModel.Composition.Registration`, `System.ComponentModel.Annotations` | Conectan las partes de programas muy grandes. En Vampire basta con pasar valores y funciones |
| 54 | `System.Runtime.Serialization.Formatters`, `System.Runtime.Serialization.Primitives`, `System.Runtime.Serialization.Schema`, `System.Private.DataContractSerialization`, `System.Formats.Nrbf`, `Microsoft.XmlSerializer.Generator` | Formatos antiguos; algunos son inseguros |
| 55 | `Microsoft.Win32.Primitives`, `Microsoft.Win32.Registry`, `Microsoft.Win32.Registry.AccessControl`, `Microsoft.Win32.SystemEvents`, `System.Management`, `System.Diagnostics.EventLog`, `System.Diagnostics.PerformanceCounter`, `System.Diagnostics.FileVersionInfo`, `System.ServiceProcess.ServiceController`, `System.Windows.Extensions`, `System.DirectoryServices`, `System.DirectoryServices.AccountManagement`, `System.DirectoryServices.Protocols`, `System.IO.Packaging` | Son de Windows o de redes de oficina. Se pueden usar con `extern` |
| 56 | `System.Security.AccessControl`, `System.Security.Claims`, `System.Security.Permissions`, `System.Security.Principal.Windows`, `System.IO.FileSystem.AccessControl`, `System.IO.Pipes.AccessControl`, `System.Threading.AccessControl` | Permisos de Windows. Los de Vampire están en la cabecera de cada archivo |
| 57 | `System.Threading.Overlapped`, `System.Threading.RateLimiting`, `System.Linq.AsyncEnumerable`, `Microsoft.Bcl.AsyncInterfaces`, `System.IO.Pipelines`, `System.ComponentModel.EventBasedAsync` | Otras formas de esperar. `legion` cubre los usos comunes con una sola |
| 58 | `Microsoft.VisualBasic.Core`, `Microsoft.NETCore.Platforms`, `System.Runtime.CompilerServices.VisualC`, `System.Runtime.InteropServices.JavaScript`, `System.Net.WebProxy` | Son piezas internas de .NET o para otros lenguajes. `cuervo` ya usa el proxy del sistema |
