"""Writes the results that the tests of the forecasts compare with.

The file has the revenue of five companies by quarter. For each one this script stores what ``statsmodels``
gives, once with fixed weights and once with the weights that it finds itself. The starting values come from
here and not from the app, so the tests also check them. Start it with
``uv run --frozen python -I forecast_references.py`` in this folder.
"""

import json
from pathlib import Path
from typing import Any

import numpy as np
import statsmodels
from numpy.typing import NDArray
from statsmodels.tsa.exponential_smoothing.initialization import _initialization_heuristic
from statsmodels.tsa.forecasting.theta import ThetaModel
from statsmodels.tsa.holtwinters import ExponentialSmoothing, HoltWintersResults

FILE = Path(__file__).resolve().parent.parent / "crates/fg-core/tests/fixtures/forecast_references.json"
SEASONS = 4
STEPS = 4
FIRST_LINE = 10
DAMPING = (0.8, 0.98)
FIXED = {"smoothing_level": 0.4, "smoothing_trend": 0.2, "smoothing_seasonal": 0.3, "damping_trend": 0.9}

Series = NDArray[np.float64]


def starting_values(logarithms: Series) -> dict[str, Any]:
    """Find the first level, trend and seasons as in section 2.6.1 of Hyndman and others (2008).

    The seasons are those of ``statsmodels``. It draws the first line through the averages of one year. The
    book draws it through the quarters without their seasons, and so does this function.

    Parameters
    ----------
    logarithms : Series
        Logarithms of the amounts.

    Returns
    -------
    dict[str, Any]
        Arguments of ``ExponentialSmoothing``.
    """
    _, _, seasons = _initialization_heuristic(logarithms, "add", "add", SEASONS)
    without = logarithms[:FIRST_LINE] - np.resize(seasons, FIRST_LINE)
    trend, level = np.polyfit(np.arange(1, FIRST_LINE + 1), without, 1)
    return {"initial_level": level, "initial_trend": trend, "initial_seasonal": seasons}


def next_quarters(result: HoltWintersResults) -> list[float]:
    """Continue the smoothing from its last level, trend and seasons.

    ``result.forecast`` is not used. In 0.15.0 it replaces the last season with the one of a year before, so
    its fourth quarter is wrong: see ``s[nobs + m - 1 :]`` in ``holtwinters/model.py``. The separate
    ``ETSModel`` gives the numbers of this function.

    Parameters
    ----------
    result : HoltWintersResults
        A fitted model.

    Returns
    -------
    list[float]
        Amounts of the next quarters.
    """
    damped = np.cumsum(result.params["damping_trend"] ** np.arange(1, STEPS + 1))
    logarithms = result.level[-1] + damped * result.trend[-1] + result.season[-SEASONS:]
    return [float(amount) for amount in np.exp(logarithms)]


def holt_winters(history: Series) -> dict[str, Any]:
    """Forecast with the damped method of Holt and Winters on the logarithm.

    Parameters
    ----------
    history : Series
        Amounts by quarter.

    Returns
    -------
    dict[str, Any]
        Forecasts and squared errors, with fixed weights and with the best ones.
    """
    logarithms = np.log(history)
    model = ExponentialSmoothing(
        logarithms,
        trend="add",
        damped_trend=True,
        seasonal="add",
        seasonal_periods=SEASONS,
        initialization_method="known",
        bounds={"damping_trend": DAMPING},
        **starting_values(logarithms),
    )
    fixed = model.fit(optimized=False, **FIXED)
    best = model.fit()
    return {
        "fixed": {
            "weights": list(FIXED.values()),
            "error": float(fixed.sse),
            "next": next_quarters(fixed),
        },
        "best": {
            "weights": [float(best.params[name]) for name in FIXED],
            "error": float(best.sse),
            "next": next_quarters(best),
        },
    }


def theta(history: Series) -> dict[str, Any]:
    """Forecast with the Theta method, always without the seasons.

    Parameters
    ----------
    history : Series
        Amounts by quarter.

    Returns
    -------
    dict[str, Any]
        The weight of the level and the forecasts.
    """
    model = ThetaModel(history, period=SEASONS, deseasonalize=True, use_test=False, method="multiplicative")
    result = model.fit()
    return {"weight": float(result.params["alpha"]), "next": np.asarray(result.forecast(STEPS)).tolist()}


def main() -> None:
    """Write the results next to the amounts of each company."""
    content = json.loads(FILE.read_text(encoding="utf-8"))
    for series in content["series"]:
        history = np.asarray(series["history"], dtype=np.float64)
        series["holt_winters"] = holt_winters(history)
        series["theta"] = theta(history)
    content = {"made_with": f"statsmodels {statsmodels.__version__}", "series": content["series"]}
    FILE.write_text(json.dumps(content, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
