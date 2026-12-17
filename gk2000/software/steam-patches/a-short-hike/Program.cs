// Patches A Short Hike's Assembly-CSharp.dll so that GameActionSet.GetButtonName returns "?"
// instead of throwing when an action has no binding yet.
//
// With French (or any non-English language without a custom font) saved, the game applies the
// language while GameUserInput.Start runs, before the action set and its bindings are loaded.
// Refreshing the texts asks for the Confirm button's name, GetButtonName dereferences a null
// binding, and the exception aborts GameUserInput.Start and TitleScreen.Start: the title shows
// "press {{ConfirmButton}} to start ##press2start" over its menu.
//
// Usage: HikePatch ORIGINAL_DLL PATCHED_DLL
// The original's folder must hold the game's other managed assemblies (for type resolution).

using Mono.Cecil;
using Mono.Cecil.Cil;

const string TypeName = "QuickUnityTools.Input.GameActionSet";
const string MethodName = "GetButtonName";
const string NameGetter = "InControl.BindingSource::get_Name()";
const string Placeholder = "?";

if (args.Length != 2)
{
    Console.Error.WriteLine("Usage: HikePatch ORIGINAL_DLL PATCHED_DLL");
    return 2;
}
string originalPath = Path.GetFullPath(args[0]);
string patchedPath = Path.GetFullPath(args[1]);

var resolver = new DefaultAssemblyResolver();
resolver.AddSearchDirectory(Path.GetDirectoryName(originalPath)!);
using var assembly = AssemblyDefinition.ReadAssembly(
    originalPath, new ReaderParameters { AssemblyResolver = resolver, ReadingMode = ReadingMode.Immediate });

var type = assembly.MainModule.GetType(TypeName)
    ?? throw new InvalidOperationException($"type {TypeName} not found");
var method = type.Methods.Single(m => m.Name == MethodName && m.Parameters.Count == 1);
var body = method.Body;

// The method ends with `return bindingSource.Name;`: ldloc <bindingSource>; callvirt get_Name; ret.
var getters = body.Instructions
    .Where(i => i.OpCode == OpCodes.Callvirt
        && i.Operand is MethodReference m && m.FullName.EndsWith(NameGetter)
        && i.Next?.OpCode == OpCodes.Ret
        && i.Previous?.OpCode.Code is Code.Ldloc_0 or Code.Ldloc_1 or Code.Ldloc_2 or Code.Ldloc_3
            or Code.Ldloc_S or Code.Ldloc)
    .ToList();
if (getters.Count != 1)
{
    throw new InvalidOperationException(
        $"expected one `return binding.Name` in {TypeName}.{MethodName}, found {getters.Count}: "
        + "the game changed, check the patch");
}
var getter = getters[0];

// Insert the check between the load and the call, so that branches to the load still pass it:
//   ldloc binding; dup; brtrue getter; pop; ldstr "?"; ret; getter: callvirt get_Name; ret
var il = body.GetILProcessor();
il.InsertBefore(getter, il.Create(OpCodes.Dup));
il.InsertBefore(getter, il.Create(OpCodes.Brtrue, getter));
il.InsertBefore(getter, il.Create(OpCodes.Pop));
il.InsertBefore(getter, il.Create(OpCodes.Ldstr, Placeholder));
il.InsertBefore(getter, il.Create(OpCodes.Ret));
body.MaxStackSize = Math.Max(body.MaxStackSize, 2);

assembly.Write(patchedPath);
Console.WriteLine($"patched {TypeName}.{MethodName} -> {patchedPath}");
return 0;
