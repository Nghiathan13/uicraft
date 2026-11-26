#pragma once

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <new>
#include <numeric>
#include <sstream>
#include <string>
#include <vector>

// ============================================================================
// Global C++ Allocation Counter (1:1 equivalent to Rust CountingAllocator)
// ============================================================================

inline std::atomic<uint64_t> g_alloc_count{0};
inline std::atomic<uint64_t> g_alloc_bytes{0};

void* operator new(std::size_t sz) {
    if (sz == 0) sz = 1;
    g_alloc_count.fetch_add(1, std::memory_order_relaxed);
    g_alloc_bytes.fetch_add(static_cast<uint64_t>(sz), std::memory_order_relaxed);
    void* p = std::malloc(sz);
    if (!p) throw std::bad_alloc();
    return p;
}

void* operator new[](std::size_t sz) {
    return ::operator new(sz);
}

void* operator new(std::size_t sz, std::align_val_t al) {
    std::size_t align = static_cast<std::size_t>(al);
    if (sz == 0) sz = align;
    std::size_t padded = (sz + align - 1) & ~(align - 1);
    g_alloc_count.fetch_add(1, std::memory_order_relaxed);
    g_alloc_bytes.fetch_add(static_cast<uint64_t>(padded), std::memory_order_relaxed);
    void* p = std::aligned_alloc(align, padded);
    if (!p) throw std::bad_alloc();
    return p;
}

void* operator new[](std::size_t sz, std::align_val_t al) {
    return ::operator new(sz, al);
}

void operator delete(void* p) noexcept { std::free(p); }
void operator delete[](void* p) noexcept { std::free(p); }
void operator delete(void* p, std::size_t) noexcept { std::free(p); }
void operator delete[](void* p, std::size_t) noexcept { std::free(p); }
void operator delete(void* p, std::align_val_t) noexcept { std::free(p); }
void operator delete[](void* p, std::align_val_t) noexcept { std::free(p); }
void operator delete(void* p, std::size_t, std::align_val_t) noexcept { std::free(p); }
void operator delete[](void* p, std::size_t, std::align_val_t) noexcept { std::free(p); }

struct AllocSnap {
    uint64_t count;
    uint64_t bytes;
};

inline AllocSnap alloc_snapshot() {
    return {
        g_alloc_count.load(std::memory_order_relaxed),
        g_alloc_bytes.load(std::memory_order_relaxed),
    };
}

inline double read_vm_hwm_mb() {
    std::ifstream f("/proc/self/status");
    std::string line;
    while (std::getline(f, line)) {
        if (line.rfind("VmHWM:", 0) == 0) {
            std::istringstream iss(line.substr(6));
            uint64_t kb = 0;
            if (iss >> kb) {
                return static_cast<double>(kb) / 1024.0;
            }
        }
    }
    return 0.0;
}

inline double now_us_since(const std::chrono::steady_clock::time_point& t0) {
    auto dt = std::chrono::steady_clock::now() - t0;
    return std::chrono::duration<double, std::micro>(dt).count();
}

inline void emit_record(
    const std::string& framework,
    const std::string& scenario,
    const std::string& scope_tag,
    std::vector<double> times_us,
    uint64_t allocs_delta,
    uint64_t bytes_delta,
    const std::string& extra_json = "{}"
) {
    const std::size_t n = std::max<std::size_t>(times_us.size(), 1);
    std::sort(times_us.begin(), times_us.end());
    auto pct = [&](double p) -> double {
        std::size_t idx = static_cast<std::size_t>(std::llround(p * static_cast<double>(n - 1)));
        if (idx >= n) idx = n - 1;
        return times_us[idx];
    };
    double sum = std::accumulate(times_us.begin(), times_us.end(), 0.0);
    double mean = sum / static_cast<double>(n);
    double rss = read_vm_hwm_mb();

    std::cout << std::fixed << std::setprecision(3)
              << "{\"framework\":\"" << framework
              << "\",\"scenario\":\"" << scenario
              << "\",\"scope_tag\":\"" << scope_tag
              << "\",\"samples\":" << n
              << ",\"median_us\":" << pct(0.50)
              << ",\"p95_us\":" << pct(0.95)
              << ",\"p99_us\":" << pct(0.99)
              << ",\"mean_us\":" << mean
              << ",\"allocs_per_iter\":" << (static_cast<double>(allocs_delta) / static_cast<double>(n))
              << ",\"bytes_per_iter\":" << (static_cast<double>(bytes_delta) / static_cast<double>(n))
              << ",\"peak_rss_mb\":" << rss
              << ",\"extra\":" << extra_json
              << "}\n";
    std::cout.flush();
}
