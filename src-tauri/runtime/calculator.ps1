# Fixed, application-specific UI Automation adapter. No keyboard injection.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$expression = $env:RELAY_CALCULATION
if ($expression -cnotmatch '\A[0-9]{1,8}[-+*/][0-9]{1,8}\z') { throw 'Invalid calculation' }
$package = Get-AppxPackage -Name Microsoft.WindowsCalculator
if (!$package -or $package.PublisherId -ne '8wekyb3d8bbwe') { throw 'Missing Microsoft Calculator' }
$expected = Join-Path $package.InstallLocation 'CalculatorApp.exe'
if (!(Get-Process -Name CalculatorApp -ErrorAction Ignore)) {
    Start-Process -FilePath (Join-Path $env:SystemRoot 'System32\calc.exe')
}
function Find-CalcElement($context, $property, $value, $scope) {
    $condition = [Windows.Automation.PropertyCondition]::new($property, $value)
    $context.FindFirst($scope, $condition)
}
$window = $null
for ($attempt=0; $attempt -lt 40; $attempt++) {
    Start-Sleep -Milliseconds 250
    $apps = @(Get-Process -Name CalculatorApp -ErrorAction Ignore | Where-Object { $_.Path -eq $expected })
    if ($apps.Count -ne 1) { continue }
    $handle = $apps[0].MainWindowHandle
    if ($handle -eq [IntPtr]::Zero) { continue }
    $window = [Windows.Automation.AutomationElement]::FromHandle($handle)
    if ($window.Current.ProcessId -ne $apps[0].Id) { continue }
    $display = Find-CalcElement $window ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'CalculatorResults' 'Descendants'
    if (!$display -and $apps[0].MainWindowTitle) {
        # Some Windows versions host the visible UWP controls inside an application frame.
        $frame = Find-CalcElement ([Windows.Automation.AutomationElement]::RootElement) ([Windows.Automation.AutomationElement]::NameProperty) $apps[0].MainWindowTitle 'Children'
        if ($frame -and $frame.Current.ClassName -eq 'ApplicationFrameWindow') {
            $window = $frame
            $display = Find-CalcElement $window ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'CalculatorResults' 'Descendants'
        }
    }
    if ($display -and $display.Current.ProcessId -eq $apps[0].Id) { break }
    $display = $null
}
if (!$display) { throw 'Open one Calculator window in Standard mode' }
$operators = @{ '+'='plusButton'; '-'='minusButton'; '*'='multiplyButton'; '/'='divideButton' }
$ids = @('clearButton')
foreach ($c in $expression.ToCharArray()) {
    if ([char]::IsDigit($c)) { $ids += "num$($c)Button" }
    else { $ids += $operators[[string]$c] }
}
$ids += 'equalButton'
$controls = foreach ($id in $ids) {
    $control = Find-CalcElement $window ([Windows.Automation.AutomationElement]::AutomationIdProperty) $id 'Descendants'
    if (!$control -or $control.Current.ProcessId -ne $apps[0].Id -or $control.Current.IsOffscreen) { throw 'Calculator control unavailable' }
    $control.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
}
foreach ($control in $controls) {
    $control.Invoke()
    Start-Sleep -Milliseconds 80
}
Start-Sleep -Milliseconds 200
[Console]::Write($display.Current.Name)
