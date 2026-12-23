type Press = { turn: number, cell: number }

let lights = 0
function play(action: Press): string {
    // Each move flips one lantern and its orthogonal neighbours.
    lights ^= [11, 23, 38, 89, 186, 308, 200, 464, 416][action.cell]
    return JSON.stringify({turn: action.turn, lights})
}

"ready"
