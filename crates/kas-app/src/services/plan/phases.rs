//! Phase upsert, insert-shift and delete with optional reassignment.

use super::service::{PlanService, missing_phase};
use crate::services::lookup::{not_found, save_task};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Phase, PhaseId, PhaseInput, ProjectId};

pub(super) async fn upsert_phase(
    service: &PlanService,
    project: ProjectId,
    id: Option<PhaseId>,
    input: PhaseInput,
) -> AppResult<Phase> {
    service.require_project(project).await?;
    let mut phases = service.plans.phases(project).await?;
    let saved = match id {
        Some(phase_id) => update_phase(service, project, phase_id, input, &mut phases).await?,
        None => insert_phase(service, project, input, &mut phases).await?,
    };
    service.changed(project);
    Ok(saved)
}

async fn insert_phase(
    service: &PlanService,
    project: ProjectId,
    input: PhaseInput,
    phases: &mut [Phase],
) -> AppResult<Phase> {
    let number = match input.number {
        Some(number) => {
            shift_from(service, phases, number, None).await?;
            number
        }
        None => next_number(phases),
    };
    let id = PhaseId::from_uuid(service.deps.ids.next_uuid());
    let phase = Phase::new(id, project, input, number, service.deps.clock.now())?;
    service.plans.save_phase(&phase).await?;
    Ok(phase)
}

async fn update_phase(
    service: &PlanService,
    project: ProjectId,
    phase_id: PhaseId,
    input: PhaseInput,
    phases: &mut [Phase],
) -> AppResult<Phase> {
    let mut phase = find_phase(phases, phase_id)?;
    ProjectScope::Project(project)
        .check_ref(&phase)
        .map_err(|_| missing_phase(phase_id))?;
    let number = match input.number {
        Some(number) if number != phase.number() => {
            shift_from(service, phases, number, Some(phase_id)).await?;
            number
        }
        Some(number) => number,
        None => phase.number(),
    };
    phase.update(input, number)?;
    service.plans.save_phase(&phase).await?;
    Ok(phase)
}

async fn shift_from(
    service: &PlanService,
    phases: &mut [Phase],
    from: u32,
    skip: Option<PhaseId>,
) -> AppResult<()> {
    let mut moving: Vec<usize> = phases
        .iter()
        .enumerate()
        .filter(|(_, phase)| phase.number() >= from && skip != Some(phase.id()))
        .map(|(index, _)| index)
        .collect();
    moving.sort_by_key(|index| std::cmp::Reverse(phases[*index].number()));
    for index in moving {
        let phase = &mut phases[index];
        let input = PhaseInput {
            number: None,
            name: phase.name().to_owned(),
            goal: phase.goal().to_owned(),
            exit_criteria: phase.exit_criteria().to_vec(),
        };
        phase.update(input, phase.number().saturating_add(1))?;
        service.plans.save_phase(phase).await?;
    }
    Ok(())
}

fn next_number(phases: &[Phase]) -> u32 {
    phases
        .iter()
        .map(Phase::number)
        .max()
        .map_or(1, |max| max.saturating_add(1))
}

fn find_phase(phases: &[Phase], id: PhaseId) -> AppResult<Phase> {
    not_found(
        "phase",
        id.to_string(),
        phases.iter().find(|phase| phase.id() == id).cloned(),
    )
}

pub(super) async fn delete_phase(
    service: &PlanService,
    project: ProjectId,
    id: PhaseId,
    reassign_to: Option<PhaseId>,
) -> AppResult<()> {
    service.require_project(project).await?;
    let phases = service.plans.phases(project).await?;
    find_phase(&phases, id)?;
    if let Some(target) = reassign_to {
        find_phase(&phases, target)?;
        if target == id {
            return Err(AppError::Validation(
                "cannot reassign a phase onto itself".into(),
            ));
        }
    }
    let assigned: Vec<_> = service
        .deps
        .tasks
        .list_by_project(project)
        .await?
        .into_iter()
        .filter(|task| task.phase_id() == Some(id))
        .collect();
    if !assigned.is_empty() && reassign_to.is_none() {
        return Err(AppError::Validation(
            "phase has tasks; pass reassign_to to delete it".into(),
        ));
    }
    if let Some(target) = reassign_to {
        for mut task in assigned {
            task.set_phase(Some(target));
            save_task(&service.deps, task).await?;
        }
    }
    service.plans.delete_phase(project, id).await?;
    service.changed(project);
    Ok(())
}
