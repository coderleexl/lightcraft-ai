param([string]$Destination = (Join-Path $env:LOCALAPPDATA 'LightCraft-AI\portrait'))
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force $Destination

function Get-VerifiedFile($url, $path, $hash) {
    if ((Test-Path -LiteralPath $path) -and ((Get-FileHash -LiteralPath $path).Hash -eq $hash)) { return }
    $download = "$path.$([guid]::NewGuid()).tmp"
    try {
        & curl.exe --fail --location --retry 3 --output $download $url
        if ($LASTEXITCODE -ne 0 -or (Get-FileHash -LiteralPath $download).Hash -ne $hash) { throw "Download/checksum failed for $url" }
        Move-Item -LiteralPath $download -Destination $path -Force
    } finally {
        if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download }
    }
}

function New-PythonEnv($dir) {
    $python = Join-Path $dir 'Scripts\python.exe'
    if (-not (Test-Path -LiteralPath $python)) {
        & python -m venv $dir
        if ($LASTEXITCODE -ne 0) { throw 'Python venv creation failed. Use 64-bit Python 3.13.' }
    }
    return $python
}

function Install-Packages($python, $packages) {
    & $python -m pip install --disable-pip-version-check --only-binary=:all: @packages
    if ($LASTEXITCODE -ne 0) { throw 'Python package installation failed.' }
}

$py = New-PythonEnv (Join-Path $Destination 'venv')
Install-Packages $py @('opencv-contrib-python==4.12.0.88', 'mediapipe==0.10.32', 'numpy==2.2.6', 'onnxruntime==1.32.0')
$zoo = '48b10fa505aeb51fbd127fc60a5c660040e823b7'
$rev = '36bf4aa9b334957806b65f8eaf7a319aedd45dd3'
Get-VerifiedFile "https://media.githubusercontent.com/media/opencv/opencv_zoo/$zoo/models/face_detection_yunet/face_detection_yunet_2023mar.onnx" (Join-Path $Destination 'yunet.onnx') '8F2383E4DD3CFBB4553EA8718107FC0423210DC964F9F4280604804ED2552FA4'
Get-VerifiedFile 'https://github.com/yakhyo/face-parsing/releases/download/weights/resnet18_v2.onnx' (Join-Path $Destination 'parsing.onnx') 'E2BE78C67F667D59D2AB4A21071B00954824C4C3B329DD92593AFD319DD70A16'
$generator = Join-Path $Destination 'retouch_generator.onnx'
if (-not (Test-Path -LiteralPath $generator)) {
    $buildDir = Join-Path $Destination 'model-build'
    $null = New-Item -ItemType Directory -Force $buildDir
    $checkpoint = Join-Path $buildDir 'pytorch_model.pt'
    Get-VerifiedFile "https://media.githubusercontent.com/media/aoguai/skin-retouching-onnxruntime/$rev/pytorch_model.pt" $checkpoint '760D0C0B95C4E0A692165677FE2B82DBDF8FBBD4A3780CA966599C627B082993'
    $exporter = Join-Path $buildDir 'export_generator.py'
    Get-VerifiedFile "https://raw.githubusercontent.com/aoguai/skin-retouching-onnxruntime/$rev/export_skin_retouching_onnx.py" $exporter 'BDB2225BE33B3784A7C9828980F5E75E40F4DC9779A6D7306F9343006D3025FA'
    $builder = New-PythonEnv (Join-Path $buildDir 'venv')
    Install-Packages $builder @('torch==2.9.1','onnx==1.20.0')
    & $builder $exporter --model-dir $buildDir --skip-local --skip-face
    if ($LASTEXITCODE -ne 0) { throw 'ABPN ONNX conversion failed.' }
    Move-Item -LiteralPath (Join-Path $buildDir 'retouch_generator.onnx') -Destination $generator
}
Get-VerifiedFile 'https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task' (Join-Path $Destination 'pose_landmarker_lite.task') '59929E1D1EE95287735DDD833B19CF4AC46D29BC7AFDDBBF6753C459690D574A'
foreach ($module in 'analysis.py','color.py','worker.py','native.py','face_tools.py','body_tools.py') {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $module) -Destination (Join-Path $Destination $module) -Force
}
