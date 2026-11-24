use aoc_rust::{grid::*, input::*, math::*, search::*};
use std::borrow::Cow;
use std::num::NonZeroU64;

#[test]
fn sections_keep_interior_line_endings_and_skip_whitespace_separators() {
    let text = "\r\n alpha\r\nbeta\r\n \t\r\n  \n gamma  \n";
    assert_eq!(
        sections(text).collect::<Vec<_>>(),
        [" alpha\r\nbeta", " gamma  "]
    );
    assert_eq!(sections("\n \t\r\n").next(), None);
    assert_eq!(sections("final").next(), Some("final"));
}

#[test]
fn normalization_only_replaces_crlf_and_borrows_unchanged_text() {
    assert!(matches!(normalize_crlf("x\ry\n"), Cow::Borrowed(_)));
    assert_eq!(normalize_crlf("x\r\n\r\ny"), "x\n\ny");
}

#[test]
fn delimited_parse_preserves_empty_field_positions() {
    assert_eq!(fields(" a | | b ", '|').collect::<Vec<_>>(), ["a", "", "b"]);
    let mut numbers = parse_fields::<i16>(" -4 | nope | 18 |", '|');
    assert_eq!(numbers.next().unwrap().unwrap(), -4);
    assert_eq!(numbers.next().unwrap().unwrap_err().field(), 2);
    assert_eq!(numbers.next().unwrap().unwrap(), 18);
    assert_eq!(numbers.next().unwrap().unwrap_err().field(), 4);
    assert!(numbers.next().is_none());
}

#[test]
fn loads_local_utf8_text_without_implicit_normalization() {
    let path = std::env::temp_dir().join(format!("aoc-utilities-input-{}", std::process::id()));
    let mut file = std::fs::File::create_new(&path).unwrap();
    use std::io::Write as _;
    file.write_all("élément\r\n".as_bytes()).unwrap();
    drop(file);
    let value = read_text(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(value.unwrap(), "élément\r\n");
    assert_eq!(
        read_text(path).unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn checked_integer_operations_handle_zero_and_large_products() {
    assert_eq!(gcd(0, 0), 0);
    assert_eq!(gcd(84, 132), 12);
    assert_eq!(checked_lcm(0, u64::MAX), Some(0));
    assert_eq!(checked_lcm(u64::MAX, u64::MAX), Some(u64::MAX));
    assert_eq!(checked_lcm(u64::MAX, 2), None);
    assert_eq!(checked_lcm(84, 132), Some(924));
    assert_eq!(checked_factorial(0), Some(1));
    assert_eq!(checked_factorial(20), Some(2_432_902_008_176_640_000));
    assert_eq!(checked_factorial(21), None);
    assert_eq!(checked_binomial(4, 5), Some(0));
    assert_eq!(checked_binomial(67, 33), Some(14_226_520_737_620_288_370));
    assert_eq!(checked_binomial(68, 34), None);
}

#[test]
fn modular_operations_handle_wide_operands_and_negative_residues() {
    let largest = NonZeroU64::MAX;
    let m = NonZeroU64::new(13).unwrap();
    assert_eq!(add_mod(u64::MAX - 1, u64::MAX - 1, largest), u64::MAX - 2);
    assert_eq!(mul_mod(u64::MAX - 1, u64::MAX - 1, largest), 1);
    assert_eq!(pow_mod(7, 128, m), 3);
    assert_eq!(pow_mod(0, 0, NonZeroU64::MIN), 0);
    assert_eq!(modulo(-1, largest), u64::MAX - 1);
    assert_eq!(modulo(-14, m), 12);
}

#[test]
fn permutations_and_combinations_cover_duplicates_and_empty_choices() {
    assert_eq!(
        permutations(vec![2, 1, 1]).collect::<Vec<_>>(),
        [[1, 1, 2], [1, 2, 1], [2, 1, 1]]
    );
    let mut final_order = [3, 3, 2, 1];
    assert!(!next_permutation(&mut final_order));
    assert_eq!(final_order, [3, 3, 2, 1]);
    assert_eq!(permutations(Vec::<u32>::new()).count(), 1);
    assert_eq!(
        combinations(4, 2).collect::<Vec<_>>(),
        [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]]
    );
    assert_eq!(combinations(0, 0).next(), Some(Vec::new()));
    assert_eq!(combinations(2, 3).next(), None);
}

#[test]
fn interval_union_and_intersection_use_half_open_bounds() {
    assert_eq!(intersection(-10..0, -5..1), Some(-5..0));
    assert_eq!(intersection(0..3, 3..5), None);
    let (lower, upper) = (7, 6);
    assert_eq!(
        merge_intervals([5..7, -4..0, -2..4, 4..5, 9..10, lower..upper, 8..8]),
        [-4..7, 9..10]
    );
}

#[test]
fn points_reject_coordinate_and_distance_overflow() {
    assert_eq!(
        Point([3, -1, 9]).checked_offset([-2, 5, 0]),
        Some(Point([1, 4, 9]))
    );
    assert_eq!(Point([i64::MAX, 0]).checked_offset([1, 0]), None);
    assert_eq!(
        Point([i64::MIN]).manhattan(Point([i64::MAX])),
        Some(u64::MAX)
    );
    assert_eq!(Point([i64::MIN, 0]).manhattan(Point([i64::MAX, 1])), None);
    assert_eq!(Direction::North.step(Point([3, 2])), Some(Point([3, 1])));
}

#[test]
fn grids_check_dimensions_and_visit_neighbors_in_documented_order() {
    assert!(matches!(
        Grid::<char>::from_vec(i64::MAX as usize, 3, vec![]),
        Err(GridError::DimensionOverflow)
    ));
    assert!(matches!(
        Grid::from_rows([vec![1, 2], vec![3]]),
        Err(GridError::RaggedRow {
            row: 2,
            expected: 2,
            actual: 1
        })
    ));
    assert!(matches!(
        Grid::from_vec(2, 2, vec![0, 1]),
        Err(GridError::Length {
            expected: 4,
            actual: 2
        })
    ));
    let mut grid = Grid::from_rows([vec!['a', 'b', 'c'], vec!['d', 'e', 'f']]).unwrap();
    assert_eq!((grid.width(), grid.height()), (3, 2));
    assert_eq!(grid.get(Point([-1, 0])), None);
    *grid.get_mut(Point([2, 1])).unwrap() = 'F';
    assert_eq!(grid.get(Point([2, 1])), Some(&'F'));
    assert_eq!(
        grid.positions().collect::<Vec<_>>(),
        [
            Point([0, 0]),
            Point([1, 0]),
            Point([2, 0]),
            Point([0, 1]),
            Point([1, 1]),
            Point([2, 1])
        ]
    );
    assert_eq!(
        grid.neighbors4(Point([1, 0])).collect::<Vec<_>>(),
        [Point([2, 0]), Point([1, 1]), Point([0, 0])]
    );
    assert_eq!(
        grid.neighbors8(Point([0, 0])).collect::<Vec<_>>(),
        [Point([1, 0]), Point([0, 1]), Point([1, 1])]
    );
    assert_eq!(grid.neighbors8(Point([-1, 0])).count(), 0);
    assert_eq!(
        Grid::<u32>::from_vec(0, 2, vec![])
            .unwrap()
            .positions()
            .count(),
        0
    );
}

#[test]
fn flood_fill_cannot_cross_walls_diagonally_or_start_outside() {
    let picture = Grid::from_rows([vec!['.', '.', '#'], vec!['#', '#', '.']]).unwrap();
    let visits = picture.flood_fill(Point([0, 0]), |_, value| *value == '.');
    assert_eq!(visits, [Point([0, 0]), Point([1, 0])]);
    assert!(
        picture
            .flood_fill(Point([0, 1]), |_, value| *value == '.')
            .is_empty()
    );
    assert!(picture.flood_fill(Point([3, 0]), |_, _| true).is_empty());
}

#[test]
fn graph_orders_and_components_handle_cycles_and_duplicate_edges() {
    let edges: [&[usize]; 5] = [&[1, 2, 1], &[0, 3], &[0, 3], &[1, 2, 3], &[]];
    let neighbors = |node: &usize| edges[*node].iter().copied();
    assert_eq!(
        breadth_first(0, neighbors).collect::<Vec<_>>(),
        [(0, 0), (1, 1), (2, 1), (3, 2)]
    );
    assert_eq!(depth_first(0, neighbors).collect::<Vec<_>>(), [0, 1, 3, 2]);
    assert_eq!(
        connected_components([4, 2, 0, 4], neighbors),
        [vec![4], vec![2, 0, 3, 1]]
    );
}

#[test]
fn weighted_search_reopens_nodes_with_an_admissible_inconsistent_heuristic() {
    let edges: [&[(usize, u64)]; 4] = [&[(1, 3), (2, 1)], &[(3, 3)], &[(1, 1)], &[]];
    let neighbors = |node: &usize| edges[*node].iter().copied();
    let goal = |node: &usize| *node == 3;
    let expected = Path {
        cost: 5,
        nodes: vec![0, 2, 1, 3],
    };
    assert_eq!(
        a_star(0, goal, neighbors, |node| [5, 0, 4, 0][*node])
            .unwrap()
            .unwrap(),
        expected
    );
    assert_eq!(dijkstra(0, goal, neighbors).unwrap().unwrap(), expected);
    assert_eq!(dijkstra(3, |n| *n == 0, neighbors).unwrap(), None);
    assert_eq!(
        dijkstra(3, goal, neighbors).unwrap(),
        Some(Path {
            cost: 0,
            nodes: vec![3]
        })
    );
}

#[test]
fn weighted_search_reports_only_an_unrepresentable_shortest_goal_cost() {
    let edges: [&[(usize, u64)]; 4] = [&[(1, u64::MAX - 1), (3, u64::MAX)], &[(2, 3)], &[], &[]];
    let neighbors = |node: &usize| edges[*node].iter().copied();
    assert_eq!(dijkstra(0, |node| *node == 2, neighbors), Err(CostOverflow));
    assert_eq!(
        dijkstra(0, |node| *node == 3, neighbors),
        Ok(Some(Path {
            cost: u64::MAX,
            nodes: vec![0, 3]
        }))
    );
}

#[test]
fn cycle_detection_distinguishes_tail_period_and_termination() {
    let steps = [1, 2, 3, 4, 2];
    assert_eq!(
        find_cycle(0, |n| Some(steps[*n])),
        Some(Cycle {
            prefix: 2,
            period: 3
        })
    );
    assert_eq!(
        find_cycle(7, |n| Some(*n)),
        Some(Cycle {
            prefix: 0,
            period: 1
        })
    );
    assert_eq!(find_cycle(0, |n| (*n < 5).then(|| n + 1)), None);
}
