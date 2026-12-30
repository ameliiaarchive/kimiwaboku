
import {
    initApp,
    fetchLine,
    submitEmotions
} from "./api.js";


// =====================================
// STATE
// =====================================

let appMode = "demo";
let lineChart = null;

let selectedIndicator = "LOVE";
let selectedPeriod = "1D";

const indicators = [
    "LOVE",
    "THOUGHTS",
    "MISS",
    "MEET",
    "HAPPINESS"
];


// =====================================
// DOM
// =====================================

const navigationButtons =
    document.querySelectorAll(".nav-button");

const pages =
    document.querySelectorAll(".page");

const indicatorSelect =
    document.getElementById("indicator-select");

const timeframeButtons =
    document.querySelectorAll(".timeframe");

const lineInfo =
    document.getElementById("line-info");

const saveEmotionsButton =
    document.getElementById("save-emotions");

const emotionStatus =
    document.getElementById("emotion-status");


// =====================================
// EMOTION INPUTS
// =====================================

const emotionInputs = {
    LOVE: document.getElementById("love-score"),
    THOUGHTS: document.getElementById("thoughts-score"),
    MISS: document.getElementById("miss-score"),
    MEET: document.getElementById("meet-score"),
    HAPPINESS: document.getElementById("happiness-score")
};

const emotionValues = {
    LOVE: document.getElementById("love-value"),
    THOUGHTS: document.getElementById("thoughts-value"),
    MISS: document.getElementById("miss-value"),
    MEET: document.getElementById("meet-value"),
    HAPPINESS: document.getElementById("happiness-value")
};


// =====================================
// NAVIGATION
// =====================================

navigationButtons.forEach(button => {
    button.addEventListener("click", () => {
        const pageName = button.dataset.page;

        navigationButtons.forEach(item => {
            item.classList.remove("active");
        });

        button.classList.add("active");

        pages.forEach(page => {
            page.classList.remove("active");
        });

        document.getElementById(pageName)?.classList.add("active");

        if (pageName === "line" && lineChart) {
            requestAnimationFrame(() => {
                lineChart.resize();
            });
        }
    });
});


// =====================================
// CHART
// =====================================

function createLineChart() {
    const canvas = document.getElementById("line-chart");

    if (!canvas || typeof Chart === "undefined") {
        console.error("Chart.js is not loaded");
        return;
    }

    lineChart = new Chart(canvas, {
        type: "line",

        data: {
            labels: [],

            datasets: [
                {
                    label: "My Line",
                    data: [],

                    borderColor: "#ff4d87",
                    backgroundColor: "#ff4d87",

                    borderWidth: 2,
                    pointRadius: 0,
                    pointHoverRadius: 5,

                    tension: 0.3,
                    spanGaps: true
                },

                {
                    label: "Partner's Line",
                    data: [],

                    borderColor: "#b86caa",
                    backgroundColor: "#b86caa",

                    borderWidth: 2,
                    pointRadius: 0,
                    pointHoverRadius: 5,

                    tension: 0.3,
                    spanGaps: true
                }
            ]
        },

        options: {
            responsive: true,
            maintainAspectRatio: false,

            interaction: {
                intersect: false,
                mode: "index"
            },

            plugins: {
                legend: {
                    display: false
                }
            },

            scales: {
                y: {
                    min: 1,
                    max: 10,

                    ticks: {
                        stepSize: 1,
                        color: "#b86c8e",

                        font: {
                            family: "Pixelify Sans"
                        }
                    },

                    grid: {
                        color: "#ffe3ef"
                    }
                },

                x: {
                    ticks: {
                        color: "#b86c8e",
                        maxTicksLimit: 7,

                        font: {
                            family: "Pixelify Sans"
                        }
                    },

                    grid: {
                        display: false
                    }
                }
            }
        }
    });
}


// =====================================
// LOAD LINE DATA
// =====================================

let lineRequestId = 0;

async function updateLineChart() {
    if (!lineChart) return;

    if (appMode !== "live") {
        lineChart.data.labels = [];
        lineChart.data.datasets[0].data = [];
        lineChart.data.datasets[1].data = [];
        lineChart.update();

        updateLineInfo();
        return;
    }

    const requestId = ++lineRequestId;

    if (lineInfo) {
        lineInfo.textContent = "LOADING LINE DATA...";
    }

    try {
        const result = await fetchLine(
            selectedIndicator,
            selectedPeriod
        );

        // Ignore outdated requests.
        if (requestId !== lineRequestId) return;

        const mine = result.mine || [];
        const partner = result.partner || [];

        const timestamps = [
            ...new Set([
                ...mine.map(point => point.timestamp),
                ...partner.map(point => point.timestamp)
            ])
        ].sort((a, b) => a - b);

        const mineMap = new Map(
            mine.map(point => [
                point.timestamp,
                point.value
            ])
        );

        const partnerMap = new Map(
            partner.map(point => [
                point.timestamp,
                point.value
            ])
        );

        const labels = timestamps.map(timestamp => {
            const date = new Date(timestamp);

            if (selectedPeriod === "1D") {
                return date.toLocaleTimeString("en-US", {
                    hour: "2-digit",
                    minute: "2-digit"
                });
            }

            return date.toLocaleDateString("en-US", {
                month: "short",
                day: "numeric"
            });
        });

        lineChart.data.labels = labels;

        lineChart.data.datasets[0].data =
            timestamps.map(timestamp =>
                mineMap.get(timestamp) ?? null
            );

        lineChart.data.datasets[1].data =
            timestamps.map(timestamp =>
                partnerMap.get(timestamp) ?? null
            );

        lineChart.update();

        updateLineInfo();

    } catch (error) {
        console.error("LINE loading error:", error);

        if (lineInfo) {
            lineInfo.textContent = "COULD NOT LOAD LINE DATA.";
        }
    }
}


// =====================================
// LINE INFO
// =====================================

function updateLineInfo() {
    if (!lineInfo) return;

    lineInfo.textContent =
        `INDICATOR: ${selectedIndicator} | PERIOD: ${selectedPeriod}`;
}


// =====================================
// INDICATOR SELECTION
// =====================================

if (indicatorSelect) {
    indicatorSelect.addEventListener("change", () => {
        selectedIndicator = indicatorSelect.value;
        updateLineChart();
    });
}


// =====================================
// TIMEFRAME SELECTION
// =====================================

timeframeButtons.forEach(button => {
    button.addEventListener("click", () => {
        timeframeButtons.forEach(item => {
            item.classList.remove("active");
        });

        button.classList.add("active");

        selectedPeriod = button.dataset.period;

        updateLineChart();
    });
});


// =====================================
// EMOTIONS SLIDERS
// =====================================

indicators.forEach(indicator => {
    const input = emotionInputs[indicator];
    const value = emotionValues[indicator];

    if (!input || !value) return;

    input.addEventListener("input", () => {
        value.textContent = input.value;
    });
});


// =====================================
// SAVE EMOTIONS
// =====================================

if (saveEmotionsButton) {
    saveEmotionsButton.addEventListener("click", async () => {
        if (appMode !== "live") {
            if (emotionStatus) {
                emotionStatus.textContent =
                    "OPEN THE APP THROUGH TELEGRAM TO SAVE.";
            }

            return;
        }

        const scores = {};

        indicators.forEach(indicator => {
            const input = emotionInputs[indicator];

            if (input) {
                scores[indicator.toLowerCase()] =
                    Number(input.value);
            }
        });

        saveEmotionsButton.disabled = true;
        saveEmotionsButton.textContent = "SAVING...";

        try {
            await submitEmotions(scores);

            if (emotionStatus) {
                emotionStatus.textContent =
                    "RATINGS SAVED SUCCESSFULLY.";
            }

            await updateLineChart();

        } catch (error) {
            console.error("Emotion save error:", error);

            if (emotionStatus) {
                emotionStatus.textContent =
                    "COULD NOT SAVE RATINGS.";
            }

        } finally {
            saveEmotionsButton.disabled = false;
            saveEmotionsButton.textContent = "> SAVE RATINGS";
        }
    });
}


// =====================================
// APPLICATION INITIALIZATION
// =====================================

async function startApp() {
    createLineChart();

    try {
        const app = await initApp();

        appMode = app.mode;

        console.log("Application mode:", appMode);
        console.log("User:", app.user);
        console.log("Partner:", app.partner);

        if (appMode === "live") {
            await updateLineChart();
        } else if (emotionStatus) {
            emotionStatus.textContent =
                "OPEN THROUGH TELEGRAM TO SYNC DATA.";
        }

    } catch (error) {
        console.error("Application initialization error:", error);

        if (emotionStatus) {
            emotionStatus.textContent =
                "CONNECTION ERROR. PLEASE REOPEN THE APP.";
        }
    }
}

startApp();
