@echo off
setlocal
echo ==============================================================
echo  SolidCraft KS/ASME Piping ^& Steel Family Table Generator (v0.1.0)
echo ==============================================================
echo.
echo Generating .\piping-lib\ (.sc Family Tables for Pipes, Fittings,
echo Flanges, Valves, and Structural Steel)...
echo.
python tools\generate_piping_library.py --out piping-lib --workers 4
if errorlevel 1 (
    echo.
    echo [ERROR] Library generation failed.
    echo Make sure Python 3 and solidcraft-cli.exe are installed.
    pause
    exit /b 1
)

echo.
echo ==============================================================
echo  DONE! Generated family table library in: %CD%\piping-lib
echo  In SolidCraft Preferences ^> Plugins ^> Install v0.1.0 ZIP:
echo   1) Allow [file] command group
echo   2) Browse folder for [piping-lib] -> select %CD%\piping-lib
echo ==============================================================
pause
