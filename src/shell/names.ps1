# Runs the command line in $env:KOIL_POWERSHELL_LINE, whose names with
# brackets are written as PowerShell's own Tab does ('a`[1`].txt'), each as
# the file called so (see `powershell_script` in shell.rs).
$KoilLine = $env:KOIL_POWERSHELL_LINE
$KoilEdits = & {
    $lang = 'System.Management.Automation.Language'
    $tree = [Management.Automation.Language.Parser]::ParseInput($KoilLine, [ref]$null, [ref]$null)
    $isName = { $args[0] -is "$lang.StringConstantExpressionAst" -and $args[0].Extent.Text -match '`[][*?]' }
    foreach ($name in $tree.FindAll($isName, $true)) {
        $text = $name.Value -replace '`([][*?])', '$1'
        # The argument it is, or is one of (`a, b`), and what of.
        $arg = $name
        if ($arg.Parent -is "$lang.ArrayLiteralAst") { $arg = $arg.Parent }
        $of = $arg.Parent
        $before = ''
        if ($of -is "$lang.CommandAst") {
            $at = $of.CommandElements.IndexOf($arg)
            $bound = [Management.Automation.Language.StaticParameterBinder]::BindCommand($of, $true).BoundParameters
            $parameter = $bound.Keys | Where-Object { $bound[$_].Value -eq $arg }
            if ($parameter -in 'Pattern', 'Filter', 'Include', 'Exclude') { continue }
            if ($at -eq 0) {
                if ($of.InvocationOperator -eq 'Unknown') { $before = '& ' }
            } elseif ($parameter -in 'Path', 'FilePath' -and
                (Get-Command $of.GetCommandName()).Parameters.ContainsKey('LiteralPath')) {
                # A pattern there, but not in this one.
                $last = $of.CommandElements[$at - 1]
                if ($last -is "$lang.CommandParameterAst") {
                    @{ Start = $last.Extent.StartOffset; End = $last.Extent.EndOffset; Text = '-LiteralPath' }
                } else {
                    @{ Start = $arg.Extent.StartOffset; End = $arg.Extent.StartOffset; Text = '-LiteralPath ' }
                }
            }
        } elseif ($of -isnot "$lang.InvokeMemberExpressionAst") {
            # What becomes of it isn't known (`> 'a'`, `$x = 'a'`): a pattern of only it.
            $text = $text -replace '([][*?])', '`$1'
        }
        $text = [Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent($text)
        @{ Start = $name.Extent.StartOffset; End = $name.Extent.EndOffset; Text = "$before'$text'" }
    }
}
# From the last, so the others stay where they are, and what goes before a
# name after it; once each, as an array's names have the same before it.
$KoilLast = ''
foreach ($KoilEdit in $KoilEdits | Sort-Object { $_.Start }, { $_.End } -Descending) {
    $KoilAt = "$($KoilEdit.Start) $($KoilEdit.End)"
    if ($KoilAt -eq $KoilLast) { continue }
    $KoilLast = $KoilAt
    $KoilLine = $KoilLine.Remove($KoilEdit.Start, $KoilEdit.End - $KoilEdit.Start).Insert($KoilEdit.Start, $KoilEdit.Text)
}
# Whether its last command worked, which a script block doesn't say.
$KoilBlock = [scriptblock]::Create($KoilLine + "`n`$KoilWorked = `$?")
if ($KoilLine -match '\$input\b') { $input | . $KoilBlock } else { . $KoilBlock }
if (!$KoilWorked) { exit 1 }
