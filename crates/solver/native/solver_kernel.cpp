// OpenMBS C++20 Structural Kernel:
// 1) 5-point Gauss-Legendre tapered I-beam local stiffness integrator
// 2) Jacobi-scaled partial-pivot Gaussian elimination solver accelerated by x86-64 .s SIMD kernels
//
// Zero C++ STL runtime/exception dependencies so static objects link cleanly with MSVC & Rust.

#include <cmath>
#include <cstddef>
#include <cstdint>

extern "C" {
void openmbs_axpy_f64_x64(double* y, const double* x, double alpha, std::size_t n);
double openmbs_dot_f64_x64(const double* a, const double* b, std::size_t n);
}

namespace {

constexpr double kGaussXi[5] = {
    0.04691007703066802,
    0.23076534494715845,
    0.5,
    0.7692346550528415,
    0.9530899229693319,
};

constexpr double kGaussW[5] = {
    0.11846344252809454,
    0.23931433524968324,
    0.28444444444444444,
    0.23931433524968324,
    0.11846344252809454,
};

inline double lerp(double a, double b, double xi) noexcept {
    return a + (b - a) * xi;
}

}  // namespace

extern "C" {

/// Integrates a 6x6 local Euler-Bernoulli stiffness matrix for a linearly tapered doubly-symmetric
/// I-section using 5-point Gauss-Legendre quadrature.
void openmbs_tapered_i_stiffness_cpp(
    double length,
    double e_pa,
    double depth_a,
    double depth_b,
    double bf_a,
    double bf_b,
    double tf_a,
    double tf_b,
    double tw_a,
    double tw_b,
    double* out_k36
) {
    for (int i = 0; i < 36; ++i) {
        out_k36[i] = 0.0;
    }

    const double inv_l = 1.0 / length;
    const double inv_l2 = inv_l * inv_l;

    for (int gp = 0; gp < 5; ++gp) {
        const double xi = kGaussXi[gp];
        const double w = kGaussW[gp];

        const double d = lerp(depth_a, depth_b, xi);
        const double bf = lerp(bf_a, bf_b, xi);
        const double tf = lerp(tf_a, tf_b, xi);
        const double tw = lerp(tw_a, tw_b, xi);
        const double hw = (d - 2.0 * tf) > 0.0 ? (d - 2.0 * tf) : 0.0;

        const double area = 2.0 * bf * tf + hw * tw;
        const double inertia = (bf * d * d * d - (bf - tw) * hw * hw * hw) / 12.0;

        const double ea_dx = e_pa * area * w * length;
        const double ei_dx = e_pa * inertia * w * length;

        const double ba[6] = {-inv_l, 0.0, 0.0, inv_l, 0.0, 0.0};
        const double bb[6] = {
            0.0,
            (12.0 * xi - 6.0) * inv_l2,
            (6.0 * xi - 4.0) * inv_l,
            0.0,
            (6.0 - 12.0 * xi) * inv_l2,
            (6.0 * xi - 2.0) * inv_l,
        };

        for (int i = 0; i < 6; ++i) {
            for (int j = 0; j < 6; ++j) {
                out_k36[i * 6 + j] += ba[i] * ba[j] * ea_dx + bb[i] * bb[j] * ei_dx;
            }
        }
    }
}

/// Solves a dense free-DOF linear system A * x = b (row-major n x n) using diagonal Jacobi
/// scaling and partial-pivoted Gaussian elimination backed by x86-64 .s SIMD AXPY & DOT kernels.
/// Note: `a_flat` and `b` are mutated in place; `work_scale` must hold at least `n` doubles.
/// Returns:
///   0 = success
///   1 = singular / mechanism (pivot < 1e-12)
///   2 = non-finite solution or residual > 1e-7
std::int32_t openmbs_solve_dense_cpp(
    std::size_t n,
    double* a_flat,
    const double* a_orig_flat,
    double* b,
    const double* b_orig,
    double* x_out,
    double* work_scale
) {
    if (n == 0) {
        return 0;
    }

    for (std::size_t i = 0; i < n; ++i) {
        const double diag = std::abs(a_flat[i * n + i]);
        work_scale[i] = diag > 1e-30 ? std::sqrt(diag) : 1.0;
    }

    for (std::size_t i = 0; i < n; ++i) {
        const double si = work_scale[i];
        b[i] /= si;
        double* row = a_flat + i * n;
        for (std::size_t j = 0; j < n; ++j) {
            row[j] /= (si * work_scale[j]);
        }
    }

    for (std::size_t col = 0; col < n; ++col) {
        std::size_t pivot = col;
        double best = std::abs(a_flat[col * n + col]);
        for (std::size_t r = col + 1; r < n; ++r) {
            const double val = std::abs(a_flat[r * n + col]);
            if (val > best) {
                best = val;
                pivot = r;
            }
        }
        if (best < 1e-12) {
            return 1;
        }
        if (pivot != col) {
            double* row_col = a_flat + col * n;
            double* row_piv = a_flat + pivot * n;
            for (std::size_t k = col; k < n; ++k) {
                const double tmp = row_col[k];
                row_col[k] = row_piv[k];
                row_piv[k] = tmp;
            }
            const double tmp_b = b[col];
            b[col] = b[pivot];
            b[pivot] = tmp_b;
        }

        const double diag = a_flat[col * n + col];
        const double* piv_tail = a_flat + col * n + col;
        const std::size_t rem = n - col;
        for (std::size_t r = col + 1; r < n; ++r) {
            double* row_tail = a_flat + r * n + col;
            const double factor = row_tail[0] / diag;
            if (factor != 0.0) {
                openmbs_axpy_f64_x64(row_tail, piv_tail, -factor, rem);
                b[r] -= factor * b[col];
            }
        }
    }

    for (std::size_t rev = n; rev > 0; --rev) {
        const std::size_t i = rev - 1;
        double sum = b[i];
        if (i + 1 < n) {
            const std::size_t tail = n - (i + 1);
            sum -= openmbs_dot_f64_x64(a_flat + i * n + (i + 1), x_out + (i + 1), tail);
        }
        x_out[i] = sum / a_flat[i * n + i];
    }

    for (std::size_t i = 0; i < n; ++i) {
        x_out[i] /= work_scale[i];
        if (!std::isfinite(x_out[i])) {
            return 2;
        }
    }

    double f_norm = 1.0;
    for (std::size_t i = 0; i < n; ++i) {
        const double ab = std::abs(b_orig[i]);
        if (ab > f_norm) {
            f_norm = ab;
        }
    }
    double max_res = 0.0;
    for (std::size_t i = 0; i < n; ++i) {
        const double ax = openmbs_dot_f64_x64(a_orig_flat + i * n, x_out, n);
        const double res = std::abs(ax - b_orig[i]);
        if (res > max_res) {
            max_res = res;
        }
    }
    if (max_res / f_norm > 1e-7) {
        return 2;
    }
    return 0;
}

}  // extern "C"
